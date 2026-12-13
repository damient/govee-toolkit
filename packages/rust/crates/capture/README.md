# govee-capture

Screen and audio capture for the DreamView page of Studio. It is not
published: `crates/server` builds it in.

- `ScreenCapture` keeps the newest small copy of one display, as RGB, 64 to
  512 pixels wide. `Frame::seq` grows only when the display changed.
- `AudioCapture` keeps the newest `Analysis` of one sound source, every
  10 ms: 48 bands from 30 Hz to 16 kHz and the level for a display, five
  ranges from 20 Hz to 5 kHz, a count of beats and the energy of the last
  beat. `docs/dreamview.md`, "Analysis", gives the method.
- `screen_access`, `microphone_access` and `system_audio_access` give the
  state of the permissions on macOS, and the `request_*` functions show the
  prompts.
- `session_locked` tells whether the screen of the session is locked. Only
  macOS tells: the other platforms answer `false`.

## Platforms

| | Windows | macOS | Linux |
| --- | --- | --- | --- |
| Screen | DXGI Desktop Duplication, Windows 8 and later | `ScreenCaptureKit`, macOS 12.3 and later | `Unsupported` |
| Microphone and other inputs | WASAPI, through cpal | Core Audio, through cpal | ALSA, through cpal |
| Outputs (system audio) | WASAPI loopback of one output, through cpal | the mix of the system, through `ScreenCaptureKit`, macOS 13 and later | `Unsupported` |

The crate needs macOS 14.2, the minimum of cpal 0.18. The server takes the
same cpal through rodio, so it asks for macOS 14.2 already.

The system audio comes from `ScreenCaptureKit` and not from the process tap
of Core Audio. The tap needs macOS 14.6 for a loopback in cpal, and macOS has
no public call that reads the state of its permission. `ScreenCaptureKit`
needs the Screen Recording permission, which the screen capture asks for
already.

On macOS, `outputs()` lists one entry, `system`: `ScreenCaptureKit` captures
the mix of every output.

## Permissions on macOS

| Capture | Permission | Key in `Info.plist` |
| --- | --- | --- |
| Screen | Screen Recording | none |
| Output | Screen Recording | none |
| Input | Microphone | `NSMicrophoneUsageDescription` |

The permission belongs to the app that is responsible for the process: the
desktop app, or the terminal that runs `npm run dev`. The shell tool of the
Claude desktop app has neither permission, so run the example in a terminal.

- macOS tells only whether Screen Recording is given: a refusal and no answer
  both give `Access::Undetermined`. `request_screen_access` shows the prompt
  once per app and does not wait. The user gives the permission in System
  Settings, and it takes effect at the next start of the process.
- `request_microphone_access` waits for the answer of the user.
- `ScreenCapture::start` and `AudioCapture::start` give
  `ErrorKind::Permission` before they open anything, when the permission is
  not given.

## Check it on a real machine

```sh
cargo run -p govee-capture --example probe -- screen
cargo run -p govee-capture --example probe -- output
cargo run -p govee-capture --example probe -- input
```

`screen` prints the displays, then the sequence number and the mean color of
the newest frame. Move a window: `seq` grows. Leave the screen still: it stops.
`output` and `input` print the level, the energy of the last beat, the count
of beats and a bar of the 48 bands. Play music with a clear kick: `beats` grows once per kick.

On Windows, `cargo test -p govee-capture -- --ignored` also shrinks a known
image on the GPU.

## `unsafe`

The workspace forbids `unsafe`. This crate calls the capture frameworks, so it
denies `unsafe` and allows it only in the modules that cross the FFI boundary:
`access/macos.rs`, `screen/macos.rs`, `screen/windows/` and the macOS module
of `session.rs`. Each `unsafe` block
carries a `// SAFETY:` comment. The rest of the crate holds no `unsafe` code.

## Build

On macOS, `screencapturekit` compiles a Swift bridge in its build script, so a
build needs the Xcode command line tools.

## Credit

Screen capture code from govee-mirror by Replica-, MIT:
<https://github.com/Replica-/govee-mirror>. The DXGI duplication, the GPU
downscale shader, and the spectrum of the analysis come from
its `apps/mirror/src/capture/` and `apps/mirror/src/sound/`. Each adapted file
carries the notice below.

```text
MIT License

Copyright (c) 2026 Damien Thery

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
