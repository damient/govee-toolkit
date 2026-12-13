// Adapted from govee-mirror by Replica- (https://github.com/Replica-/govee-mirror),
// `apps/mirror/src/capture/shrink.rs`, under the MIT License:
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

//! One draw: each output pixel is the mean of one block of screen pixels. It
//! reads each screen pixel once, where a mip chain rewrites the full screen.
#![allow(unsafe_code)]

use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST, ID3DBlob};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_CPU_ACCESS_READ,
    D3D11_FILTER_MIN_MAG_MIP_LINEAR, D3D11_SAMPLER_DESC, D3D11_TEXTURE_ADDRESS_CLAMP,
    D3D11_TEXTURE2D_DESC, D3D11_USAGE, D3D11_USAGE_DEFAULT, D3D11_USAGE_STAGING, D3D11_VIEWPORT,
    ID3D11Device, ID3D11DeviceContext, ID3D11PixelShader, ID3D11RenderTargetView,
    ID3D11SamplerState, ID3D11ShaderResourceView, ID3D11Texture2D, ID3D11VertexShader,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::core::{Error, PCSTR, Result};

/// Shader model 4 runs on every Direct3D 10 GPU. `new` replaces `SCALE` (a
/// power of 2), `WIDTH` and `HEIGHT`. A bilinear sample at the corner of four
/// pixels is their mean, so a block takes a quarter as many samples.
const SHADER: &str = r"
Texture2D<float4> desktop : register(t0);
SamplerState bilinear : register(s0);

float4 vs(uint id : SV_VertexID) : SV_Position {
    float2 corner = float2((id << 1) & 2, id & 2);
    return float4(corner * float2(2, -2) + float2(-1, 1), 0, 1);
}

float4 ps(float4 position : SV_Position) : SV_Target {
    int2 origin = int2(position.xy) * SCALE;
    if (SCALE == 1) {
        return desktop.Load(int3(origin, 0));
    }
    float2 pixel = float2(1.0 / WIDTH, 1.0 / HEIGHT);
    float4 sum = 0;
    [loop] for (int y = 0; y < SCALE; y += 2) {
        [loop] for (int x = 0; x < SCALE; x += 2) {
            sum += desktop.SampleLevel(bilinear, (origin + int2(x, y) + 1) * pixel, 0);
        }
    }
    return sum / (SCALE * SCALE / 4);
}
";

pub(super) struct Shrink {
    pub(super) source: (u32, u32),
    /// The size of the result: the screen divided by `2^level`.
    pub(super) size: (u32, u32),
    vertex: ID3D11VertexShader,
    pixel: ID3D11PixelShader,
    sampler: ID3D11SamplerState,
    target: ID3D11Texture2D,
    view: ID3D11RenderTargetView,
    pub(super) staging: ID3D11Texture2D,
    /// Only where the driver hands a desktop texture that no shader can read.
    copy: Option<(ID3D11Texture2D, ID3D11ShaderResourceView)>,
}

impl Shrink {
    /// Each block is `2^level` pixels on a side. Fails with the message of the
    /// compiler where the shader does not compile.
    pub(super) fn new(device: &ID3D11Device, width: u32, height: u32, level: u32) -> Result<Self> {
        let size = ((width >> level).max(1), (height >> level).max(1));
        let source = SHADER
            .replace("SCALE", &(1u32 << level).to_string())
            .replace("WIDTH", &format!("{width}.0"))
            .replace("HEIGHT", &format!("{height}.0"));
        let vs = compile(&source, c"vs", c"vs_4_0")?;
        let ps = compile(&source, c"ps", c"ps_4_0")?;
        let (mut vertex, mut pixel, mut sampler) = (None, None, None);
        let bilinear = D3D11_SAMPLER_DESC {
            Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
            MaxLOD: f32::MAX,
            ..D3D11_SAMPLER_DESC::default()
        };
        // SAFETY: the descriptions, out pointers and blobs outlive the calls.
        unsafe {
            device.CreateVertexShader(bytes(&vs), None, Some(&raw mut vertex))?;
            device.CreatePixelShader(bytes(&ps), None, Some(&raw mut pixel))?;
            device.CreateSamplerState(&raw const bilinear, Some(&raw mut sampler))?;
        }
        #[allow(clippy::cast_sign_loss)]
        let target_desc = texture(
            size,
            D3D11_USAGE_DEFAULT,
            D3D11_BIND_RENDER_TARGET.0 as u32,
            0,
        );
        #[allow(clippy::cast_sign_loss)]
        let staging_desc = texture(size, D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32);
        let (mut target, mut staging, mut view) = (None, None, None);
        // SAFETY: the descriptions and the out pointers outlive the calls.
        unsafe {
            device.CreateTexture2D(&raw const target_desc, None, Some(&raw mut target))?;
            device.CreateTexture2D(&raw const staging_desc, None, Some(&raw mut staging))?;
        }
        let target = target.ok_or_else(Error::empty)?;
        // SAFETY: the texture is live, and the out pointer outlives the call.
        unsafe { device.CreateRenderTargetView(&target, None, Some(&raw mut view)) }?;
        Ok(Self {
            source: (width, height),
            size,
            vertex: vertex.ok_or_else(Error::empty)?,
            pixel: pixel.ok_or_else(Error::empty)?,
            sampler: sampler.ok_or_else(Error::empty)?,
            target,
            view: view.ok_or_else(Error::empty)?,
            staging: staging.ok_or_else(Error::empty)?,
            copy: None,
        })
    }

    pub(super) fn run(
        &mut self,
        device: &ID3D11Device,
        context: &ID3D11DeviceContext,
        desktop: &ID3D11Texture2D,
    ) -> Result<()> {
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: the out pointer is a local that outlives the call.
        unsafe { desktop.GetDesc(&raw mut desc) };
        #[allow(clippy::cast_sign_loss)]
        let readable = desc.BindFlags & D3D11_BIND_SHADER_RESOURCE.0 as u32 != 0;
        let input = if readable {
            let mut input = None;
            // SAFETY: the desktop texture is live until the frame release.
            unsafe { device.CreateShaderResourceView(desktop, None, Some(&raw mut input)) }?;
            input.ok_or_else(Error::empty)?
        } else {
            let (copy, input) = match self.copy.take() {
                Some(made) => made,
                None => copy_of(device, &desc)?,
            };
            // SAFETY: both textures are live and have the same size and format.
            unsafe { context.CopyResource(&copy, desktop) };
            self.copy = Some((copy, input.clone()));
            input
        };
        #[allow(clippy::cast_precision_loss)]
        let viewport = D3D11_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: self.size.0 as f32,
            Height: self.size.1 as f32,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        // SAFETY: every interface is live, and the slices outlive the calls.
        unsafe {
            context.OMSetRenderTargets(Some(&[Some(self.view.clone())]), None);
            context.RSSetViewports(Some(&[viewport]));
            context.IASetInputLayout(None);
            context.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.VSSetShader(&self.vertex, None);
            context.PSSetShader(&self.pixel, None);
            context.PSSetShaderResources(0, Some(&[Some(input)]));
            context.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            context.Draw(3, 0);
            // The desktop texture goes back to DXGI: unbind its view.
            context.PSSetShaderResources(0, Some(&[None]));
            context.OMSetRenderTargets(None, None);
            context.CopyResource(&self.staging, &self.target);
        }
        Ok(())
    }
}

fn texture(size: (u32, u32), usage: D3D11_USAGE, bind: u32, cpu: u32) -> D3D11_TEXTURE2D_DESC {
    D3D11_TEXTURE2D_DESC {
        Width: size.0,
        Height: size.1,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: usage,
        BindFlags: bind,
        CPUAccessFlags: cpu,
        MiscFlags: 0,
    }
}

fn copy_of(
    device: &ID3D11Device,
    desktop: &D3D11_TEXTURE2D_DESC,
) -> Result<(ID3D11Texture2D, ID3D11ShaderResourceView)> {
    #[allow(clippy::cast_sign_loss)]
    let desc = D3D11_TEXTURE2D_DESC {
        MipLevels: 1,
        ArraySize: 1,
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
        ..*desktop
    };
    let (mut copy, mut view) = (None, None);
    // SAFETY: the description and the out pointer outlive the call.
    unsafe { device.CreateTexture2D(&raw const desc, None, Some(&raw mut copy)) }?;
    let copy = copy.ok_or_else(Error::empty)?;
    // SAFETY: the texture is live, and the out pointer outlives the call.
    unsafe { device.CreateShaderResourceView(&copy, None, Some(&raw mut view)) }?;
    Ok((copy, view.ok_or_else(Error::empty)?))
}

fn compile(source: &str, entry: &std::ffi::CStr, target: &std::ffi::CStr) -> Result<ID3DBlob> {
    let (mut code, mut errors) = (None, None);
    // SAFETY: the source, the names and the out pointers outlive the call.
    let compiled = unsafe {
        D3DCompile(
            source.as_ptr().cast(),
            source.len(),
            PCSTR::null(),
            None,
            None,
            PCSTR(entry.as_ptr().cast()),
            PCSTR(target.as_ptr().cast()),
            0,
            0,
            &raw mut code,
            Some(&raw mut errors),
        )
    };
    if let Err(error) = compiled {
        let message = errors
            .as_ref()
            .map(|blob| String::from_utf8_lossy(bytes(blob)).into_owned())
            .unwrap_or_default();
        return Err(Error::new(error.code(), message));
    }
    code.ok_or_else(Error::empty)
}

fn bytes(blob: &ID3DBlob) -> &[u8] {
    // SAFETY: the blob holds `GetBufferSize` bytes, and the slice borrows it.
    unsafe { std::slice::from_raw_parts(blob.GetBufferPointer().cast(), blob.GetBufferSize()) }
}

#[cfg(test)]
mod tests;
