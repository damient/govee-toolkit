// Adapted from govee-mirror by Replica- (https://github.com/Replica-/govee-mirror),
// `apps/mirror/src/capture/dxgi.rs`, under the MIT License:
//
// MIT License
//
// Copyright (c) 2026 Damien Thery
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in
// all copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

//! The GPU ([`super::shrink`]) and then the CPU average the desktop to the
//! target width. A still display delivers no frame.
#![allow(unsafe_code)]

use std::time::Duration;

use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION,
    D3D11_TEXTURE2D_DESC, D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ERROR_WAIT_TIMEOUT, DXGI_OUTDUPL_FRAME_INFO, IDXGIAdapter1,
    IDXGIFactory1, IDXGIOutput, IDXGIOutput1, IDXGIOutput5, IDXGIOutputDuplication, IDXGIResource,
};
use windows::core::{Error, Interface, Result};

use super::super::{Display, Image, downscale};
use super::shrink::Shrink;

pub(super) struct Output {
    pub(super) display: Display,
    adapter: IDXGIAdapter1,
    handle: IDXGIOutput,
}

pub(super) struct Duplicator {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    duplication: IDXGIOutputDuplication,
    chain: Option<Shrink>,
    /// In pixels.
    width: u32,
}

impl Duplicator {
    pub(super) fn new(output: &Output, width: u32) -> Result<Self> {
        let (mut device, mut context) = (None, None);
        // SAFETY: the adapter is live, and both out pointers outlive the call.
        unsafe {
            D3D11CreateDevice(
                &output.adapter,
                D3D_DRIVER_TYPE_UNKNOWN,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&raw mut device),
                None,
                Some(&raw mut context),
            )?;
        }
        let device: ID3D11Device = device.ok_or_else(Error::empty)?;
        let context: ID3D11DeviceContext = context.ok_or_else(Error::empty)?;

        // An HDR display duplicates in 16-bit float unless the call names an
        // 8-bit format. Only `DuplicateOutput1` takes a format.
        let duplication = match output.handle.cast::<IDXGIOutput5>() {
            // SAFETY: the interfaces are live, and the format list is a local.
            Ok(output5) => {
                unsafe { output5.DuplicateOutput1(&device, 0, &[DXGI_FORMAT_B8G8R8A8_UNORM]) }?
            }
            // SAFETY: the output and the device are live interfaces.
            Err(_) => unsafe {
                output
                    .handle
                    .cast::<IDXGIOutput1>()?
                    .DuplicateOutput(&device)
            }?,
        };

        Ok(Self {
            device,
            context,
            duplication,
            chain: None,
            width,
        })
    }

    /// `None` where the display did not change within `wait`.
    pub(super) fn next(&mut self, wait: Duration) -> Result<Option<Image>> {
        let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
        let mut resource: Option<IDXGIResource> = None;
        let timeout = u32::try_from(wait.as_millis()).unwrap_or(u32::MAX);
        // SAFETY: both out pointers are locals that outlive the call.
        match unsafe {
            self.duplication
                .AcquireNextFrame(timeout, &raw mut info, &raw mut resource)
        } {
            Ok(()) => {}
            Err(error) if error.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(None),
            Err(error) => return Err(error),
        }
        let result = self.shrink(info, resource);
        // SAFETY: the frame was acquired above, and no view of it stays bound.
        unsafe { self.duplication.ReleaseFrame() }?;
        result
    }

    fn shrink(
        &mut self,
        info: DXGI_OUTDUPL_FRAME_INFO,
        resource: Option<IDXGIResource>,
    ) -> Result<Option<Image>> {
        // A frame that moved the mouse pointer alone carries no new image.
        if info.LastPresentTime == 0 && self.chain.is_some() {
            return Ok(None);
        }
        let Some(resource) = resource else {
            return Ok(None);
        };
        let texture: ID3D11Texture2D = resource.cast()?;
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: the out pointer is a local that outlives the call.
        unsafe { texture.GetDesc(&raw mut desc) };
        if self
            .chain
            .as_ref()
            .is_none_or(|c| c.source != (desc.Width, desc.Height))
        {
            let mut level = 0;
            while (desc.Width >> (level + 1)) >= self.width {
                level += 1;
            }
            self.chain = Some(Shrink::new(&self.device, desc.Width, desc.Height, level)?);
        }
        let Some(chain) = self.chain.as_mut() else {
            return Ok(None);
        };
        chain.run(&self.device, &self.context, &texture)?;

        let (width, height) = (chain.size.0 as usize, chain.size.1 as usize);
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        // SAFETY: the texture is live, and the out pointer outlives the call.
        unsafe {
            self.context
                .Map(&chain.staging, 0, D3D11_MAP_READ, 0, Some(&raw mut mapped))
        }?;
        let pitch = mapped.RowPitch as usize;
        // SAFETY: the map holds `height` rows of `RowPitch` bytes until unmap.
        let source =
            unsafe { std::slice::from_raw_parts(mapped.pData.cast::<u8>(), pitch * height) };
        let image = downscale::shrink(source, width, height, pitch, self.width);
        // SAFETY: the texture is mapped, and `source` is not read after this.
        unsafe { self.context.Unmap(&chain.staging, 0) };
        Ok(image)
    }
}

pub(super) fn outputs() -> Result<Vec<Output>> {
    // SAFETY: the call takes no pointer.
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }?;
    let mut found = Vec::new();
    let mut a = 0;
    // SAFETY: the factory is a live interface.
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(a) } {
        let mut o = 0;
        // SAFETY: the adapter is a live interface.
        while let Ok(output) = unsafe { adapter.EnumOutputs(o) } {
            // SAFETY: the output is a live interface.
            let desc = unsafe { output.GetDesc() }?;
            if desc.AttachedToDesktop.as_bool() {
                let r = desc.DesktopCoordinates;
                let name = &desc.DeviceName;
                let len = name.iter().position(|&c| c == 0).unwrap_or(name.len());
                let display = Display {
                    id: String::from_utf16_lossy(name.get(..len).unwrap_or_default()),
                    name: format!("Display {}", found.len() + 1),
                    width: r.right.abs_diff(r.left),
                    height: r.bottom.abs_diff(r.top),
                    // The primary display holds the origin of the desktop.
                    primary: r.left == 0 && r.top == 0,
                };
                found.push(Output {
                    display,
                    adapter: adapter.clone(),
                    handle: output,
                });
            }
            o += 1;
        }
        a += 1;
    }
    Ok(found)
}

pub(super) fn find(id: Option<&str>) -> Result<Option<Output>> {
    let mut all = outputs()?;
    let index = match id {
        Some(id) => all.iter().position(|o| o.display.id == id),
        None => all
            .iter()
            .position(|o| o.display.primary)
            .or((!all.is_empty()).then_some(0)),
    };
    Ok(index.map(|i| all.swap_remove(i)))
}
