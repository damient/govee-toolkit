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

#![allow(
    clippy::panic,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss
)]

use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION,
    D3D11_SUBRESOURCE_DATA, D3D11CreateDevice,
};

use super::*;

/// Shrinks a known image on this machine's GPU: `cargo test -- --ignored`.
#[test]
#[ignore = "needs a Direct3D 10 GPU"]
fn each_pixel_is_the_mean_of_its_block() {
    let (mut device, mut context) = (None, None);
    // SAFETY: the out pointers are locals that outlive the call.
    unsafe {
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&raw mut device),
            None,
            Some(&raw mut context),
        )
    }
    .unwrap_or_else(|e| panic!("{e}"));
    let (Some(device), Some(context)) = (device, context) else {
        panic!("no device");
    };
    // 16 by 8 pixels, BGRA. Blue counts the column, green the row, red is
    // 0 or 200 on alternate columns.
    let (width, height) = (16u32, 8u32);
    let mut pixels = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let red = if x % 2 == 0 { 0 } else { 200 };
            pixels.extend_from_slice(&[(x * 10) as u8, (y * 20) as u8, red, 255]);
        }
    }
    #[allow(clippy::cast_sign_loss)]
    let desc = texture(
        (width, height),
        D3D11_USAGE_DEFAULT,
        D3D11_BIND_SHADER_RESOURCE.0 as u32,
        0,
    );
    let data = D3D11_SUBRESOURCE_DATA {
        pSysMem: pixels.as_ptr().cast(),
        SysMemPitch: width * 4,
        SysMemSlicePitch: 0,
    };
    let mut desktop = None;
    // SAFETY: the pixels and the out pointer are locals that outlive the
    // call.
    unsafe {
        device.CreateTexture2D(
            &raw const desc,
            Some(&raw const data),
            Some(&raw mut desktop),
        )
    }
    .unwrap_or_else(|e| panic!("{e}"));
    let desktop = desktop.unwrap_or_else(|| panic!("no texture"));

    // Blocks of 4 by 4: a 4 by 2 result.
    let mut shrink = Shrink::new(&device, width, height, 2).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(shrink.size, (4, 2));
    shrink
        .run(&device, &context, &desktop)
        .unwrap_or_else(|e| panic!("{e}"));
    let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
    // SAFETY: the staging texture is live, and the out pointer is a local.
    unsafe { context.Map(&shrink.staging, 0, D3D11_MAP_READ, 0, Some(&raw mut mapped)) }
        .unwrap_or_else(|e| panic!("{e}"));
    let pitch = mapped.RowPitch as usize;
    // SAFETY: the mapped staging texture holds 2 rows of `RowPitch` bytes.
    let out = unsafe { std::slice::from_raw_parts(mapped.pData.cast::<u8>(), pitch * 2) };
    for row in 0..2usize {
        for col in 0..4usize {
            let pixel = &out[row * pitch + col * 4..row * pitch + col * 4 + 4];
            // Columns 4c..4c+3 give blue 10 * (4c + 1.5). Rows 4r..4r+3 give
            // green 20 * (4r + 1.5). Red is half 0, half 200.
            let blue = 10.0 * (4.0 * col as f32 + 1.5);
            let green = 20.0 * (4.0 * row as f32 + 1.5);
            let expect = [blue, green, 100.0, 255.0];
            for (got, want) in pixel.iter().zip(expect) {
                assert!(
                    (f32::from(*got) - want).abs() <= 1.0,
                    "{row}:{col} {pixel:?}"
                );
            }
        }
    }
    // SAFETY: the texture was mapped above, and `out` is no longer read.
    unsafe { context.Unmap(&shrink.staging, 0) };
}
