// Adapted from govee-mirror by Replica- (https://github.com/Replica-/govee-mirror),
// `apps/mirror/src/capture/mod.rs`, under the MIT License:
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

//! The screen on Windows: a thread that owns the duplication and publishes
//! each change of the display.

mod dxgi;
mod shrink;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::{Display, ScreenOptions, Slot};
use crate::{CaptureError, ErrorKind, Result};

/// How long the thread waits before it opens a lost duplication again.
const RETRY: Duration = Duration::from_millis(250);
/// After this long with no duplication, the capture stops with a fault.
const GIVE_UP: Duration = Duration::from_secs(10);

/// The capture thread. Drop stops it.
#[derive(Debug)]
pub(crate) struct Running {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub(super) fn list() -> Result<Vec<Display>> {
    Ok(dxgi::outputs()
        .map_err(failed)?
        .into_iter()
        .map(|o| o.display)
        .collect())
}

pub(super) fn start(options: &ScreenOptions, slot: &Arc<Slot>) -> Result<Running> {
    let stop = Arc::new(AtomicBool::new(false));
    let (ready, opened) = mpsc::sync_channel(1);
    let (options, slot, flag) = (options.clone(), Arc::clone(slot), Arc::clone(&stop));
    // The interfaces of Direct3D stay on the thread that made them.
    let thread = thread::Builder::new()
        .name("govee-capture-screen".to_owned())
        .spawn(move || match open(&options) {
            Ok(duplicator) => {
                let _ = ready.send(Ok(()));
                run(duplicator, &options, &slot, &flag);
            }
            Err(error) => {
                let _ = ready.send(Err(error));
            }
        })
        .map_err(CaptureError::failed)?;
    match opened.recv() {
        Ok(Ok(())) => Ok(Running {
            stop,
            thread: Some(thread),
        }),
        Ok(Err(error)) => {
            let _ = thread.join();
            Err(error)
        }
        Err(_) => {
            let _ = thread.join();
            Err(CaptureError::failed(
                "the screen thread stopped before the capture opened",
            ))
        }
    }
}

fn open(options: &ScreenOptions) -> Result<dxgi::Duplicator> {
    let output = dxgi::find(options.display.as_deref())
        .map_err(failed)?
        .ok_or_else(|| {
            let id = options.display.as_deref().unwrap_or("primary");
            CaptureError::new(ErrorKind::NoDevice, format!("no display has the ID {id}"))
        })?;
    dxgi::Duplicator::new(&output, options.width).map_err(failed)
}

fn run(duplicator: dxgi::Duplicator, options: &ScreenOptions, slot: &Slot, stop: &AtomicBool) {
    let period = Duration::from_secs(1) / options.fps;
    let mut current = Some(duplicator);
    let mut lost: Option<(Instant, CaptureError)> = None;
    while !stop.load(Ordering::Relaxed) {
        let started = Instant::now();
        let Some(duplicator) = current.as_mut() else {
            // Access is lost on a mode change and on the secure desktop. A
            // new duplication picks the display up again.
            match open(options) {
                Ok(opened) => {
                    current = Some(opened);
                    lost = None;
                }
                Err(error) => {
                    let since = lost
                        .get_or_insert_with(|| (Instant::now(), error.clone()))
                        .0;
                    if error.kind == ErrorKind::NoDevice || since.elapsed() >= GIVE_UP {
                        slot.fail(error);
                        return;
                    }
                    thread::sleep(RETRY);
                }
            }
            continue;
        };
        match duplicator.next(period) {
            Ok(Some(image)) => slot.publish(image),
            // The display did not change: the last frame stays.
            Ok(None) => {}
            Err(error) => {
                lost.get_or_insert_with(|| (Instant::now(), failed(error)));
                current = None;
                thread::sleep(RETRY);
            }
        }
        if let Some(rest) = period.checked_sub(started.elapsed()) {
            thread::sleep(rest);
        }
    }
}

fn failed(error: windows::core::Error) -> CaptureError {
    CaptureError::failed(error)
}
