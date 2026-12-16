# DreamView

DreamView streams colors to the lights over `lan`, at the rate of each light.
It has two modes:

- `screen`: the colors of a display of this computer, or of the screen that
  a browser shares, mapped to the zones of the lights.
- `music`: an effect that follows the sound of an output or of an input.

Studio shows DreamView as the Live page, at `/live`.

This page is the contract between the parts: the settings file, the HTTP API,
the mapping, the effects and the ownership rule. Each part follows it. A
change to a format changes this page first.

## Parts

```
apps/studio            the DreamView page
     │  HTTP + WebSocket + events
crates/server          src/dreamview/: settings, routes, engine, mapping,
     │                 effects, ownership of the lights
     │  Sources trait
crates/server          src/capture/: screen and audio capture, analysis,
                       permissions
```

The server reads the capture through the `Sources` trait of
`src/dreamview/source.rs`. The adapter `src/dreamview/capture.rs` connects
the `capture` module to it when the `capture` feature is on (the default). A
build without the feature answers `unsupported` on each start.

The screen capture of Windows and the audio analysis come from
[govee-mirror](https://github.com/Replica-/govee-mirror) by Replica-, under
the MIT license: the DXGI duplication, the GPU downscale shader and the
spectrum of the analysis. Each adapted file of `src/capture/` carries the
notice.

## Capture

The `capture` module of the server keeps the newest small copy of one
display, as RGB, 64 to 512 pixels wide. It also keeps the newest analysis of
one sound source, every 10 ms ([Analysis](#analysis)).

| | Windows | macOS | Linux |
| --- | --- | --- | --- |
| Screen | DXGI Desktop Duplication, Windows 8 and later | `ScreenCaptureKit`, macOS 12.3 and later | `Unsupported` |
| Microphone and other inputs | WASAPI, through cpal | Core Audio, through cpal | ALSA, through cpal |
| Outputs (system audio) | WASAPI loopback of one output, through cpal | the mix of the system, through `ScreenCaptureKit`, macOS 13 and later | `Unsupported` |

The minimum version is macOS 14.2, the minimum of cpal 0.18. On macOS, a
build needs the Xcode command line tools: `screencapturekit` compiles a Swift
bridge in its build script.

On macOS, the system audio comes from `ScreenCaptureKit` and not from the
process tap of Core Audio. The tap needs macOS 14.6 for a loopback in cpal,
and macOS has no public call that reads the state of its permission. The
list of outputs holds one entry, `system`: the mix of every output.

| Capture | Permission on macOS | Key in `Info.plist` |
| --- | --- | --- |
| Screen | Screen Recording | none |
| Output | Screen Recording | none |
| Input | Microphone | `NSMicrophoneUsageDescription` |

The permission belongs to the app that is responsible for the process: the
desktop app, or the terminal that runs `npm run dev`.

- macOS tells only whether Screen Recording is given: a refusal and no
  answer both read as undetermined. The prompt shows once per app. The user
  gives the permission in System Settings, and the app must restart.
- The prompt for the microphone waits for the answer of the user.
- A capture fails with a permission fault before it opens anything, when
  the permission is not given.

To check the capture on a real machine, run the example in a terminal that
holds the permission:

```sh
cargo run -p govee-toolkit-server --example capture-probe -- screen
cargo run -p govee-toolkit-server --example capture-probe -- output
cargo run -p govee-toolkit-server --example capture-probe -- input
```

`screen` prints the displays, then the sequence number and the mean color of
the newest frame. Move a window: `seq` grows. Leave the screen still: it
stops. `output` and `input` print the level, the energy of the last beat, the
count of beats and a bar of the 48 bands. Play music with a clear kick:
`beats` grows once per kick.

On Windows, `cargo test -p govee-toolkit-server -- --ignored` also shrinks a
known image on the GPU.

The server sends over `lan` alone. A light with a segment channel gets a
stream. A light with a `color` command alone gets one color at 2 Hz (see
[Streams](#streams)). A light that does not enable `lan`, or that takes no
color over `lan`, shows in the status with its reason and receives nothing.

## Settings

The server keeps the settings in `dreamview.json` in the configuration
folder. `GET /api/dreamview/settings` reads them, and
`PUT /api/dreamview/settings` replaces them in one piece.

```json
{
  "version": "0.1.0",
  "mode": "screen",
  "lights": [],
  "room": "room-1",
  "brightness": 100,
  "light_brightness": { "AA:BB:CC:DD:EE:FF:00:11": 80 },
  "screen": {
    "display": null,
    "mapping": "grid",
    "grid": {
      "cols": 16,
      "rows": 9,
      "cells": [{ "col": 0, "row": 0, "device": "AA:BB:CC:DD:EE:FF:00:11", "from": 0, "to": 3 }]
    },
    "saturation": 1.3,
    "smoothing": 0.4,
    "black_borders": true
  },
  "music": {
    "source": { "kind": "output", "id": null },
    "effect": "pulse",
    "sensitivity": 50,
    "palette": ["#ff0044", "#00ccff"],
    "speed": 50,
    "mapping": "lights",
    "direction": "auto"
  }
}
```

| Key | Values |
| --- | ------ |
| `version` | `0.1.0`. Another version gets 400 and asks for an update of `govee-server` |
| `mode` | `screen` or `music`. A start writes the mode of its request here |
| `lights` | Device IDs. Empty: every light of `config.yaml` that takes colors over `lan` |
| `room` | A room ID of `rooms.json`, or `null` for every room. `DreamView` takes the lights of the room alone, in both modes. The room mapping of each mode takes this room, so it needs one |
| `brightness` | 0 to 100, for every light |
| `light_brightness` | 0 to 100 by device ID. A light with no entry takes 100. A light takes `brightness` times its own value |
| `screen.display` | A display ID of `GET /api/dreamview/sources`, `browser` for the screen that a browser shares (see [Browser screen](#browser-screen)), or `null` for the main display |
| `screen.mapping` | `grid` or `room` |
| `screen.grid.cols` | 1 to 96 |
| `screen.grid.rows` | 1 to 54 |
| `screen.grid.cells` | Each cell is `{ "col", "row", "device", "from", "to" }`. `col` and `row` count from 0 and stay inside the grid. `from` and `to` are zone indexes from 0, inclusive, and `from` is at most `to` |
| `screen.saturation` | 1.0 to 2.0. 1.0 keeps the colors |
| `screen.smoothing` | 0 to 0.95: the share of the last color that a zone keeps at each frame |
| `screen.black_borders` | `true` ignores black bars around the picture |
| `music.source.kind` | `output` (the sound that this computer plays) or `input` (a microphone) |
| `music.source.id` | A device ID of `GET /api/dreamview/sources`, or `null` for the default device |
| `music.effect` | `pulse`, `level`, `flash`, `keys`, `sweep`, `bloom`, `glide`, `mosaic`, `orbit`, `sparks`, `ripple`, `bounce`, `chase`, `ping_pong` or `rotate`. A file that holds `spectrum`, `energy` or `wave` reads as `sweep`, `level` or `glide` |
| `music.sensitivity` | 0 to 100. The factor on the step count of the animation of a beat: 2 at 0, 1 at 50, 0.5 at 100 |
| `music.palette` | 1 to 8 colors, `#rrggbb` |
| `music.speed` | 0 to 100. The factor on each wait of an effect: 2 at 0, 1 at 50, 0.5 at 100 |
| `music.mapping` | `lights` (each light runs the effect) or `room` (see [Room in music](#room-in-music)). A file without the key reads as `lights` |
| `music.direction` | `auto`, `width`, `depth`, `height`, `radius`, `around` or `random`: the line of the room mapping of the music mode. A file without the key reads as `auto`. A file that holds `across` or `up` reads as `width` or `height` |

A value out of range gets 400 with the name of the field. The server does not
clamp a value. A zone index past the last zone of a light has no effect: the
zone count comes from the device file and from the stream.

A change of the settings while DreamView is on applies at the next frame. A
change of `display` or of `music.source` starts the capture again. A
change of `music.mapping`, `music.direction` or `room` builds the mapping
again.
A change of `mode` or of `lights` applies at the next start.

A backup carries `dreamview.json`, and a restore puts it back. A reset of the
devices removes it, as it removes the layouts.

## API

| Route | Does |
| ----- | ---- |
| `GET /api/dreamview` | The status, see below |
| `GET /api/dreamview/settings` | The settings |
| `PUT /api/dreamview/settings` | The settings in one piece. The answer is the settings. 400 with `{ "error" }` names the first field that is not valid |
| `POST /api/dreamview/start` | `{ "mode": "screen" \| "music" }`. The answer is the status at the end of the start: `on` or `failed`. A start while DreamView is on stops the run first |
| `POST /api/dreamview/stop` | Closes the streams and puts each light back. The answer is the status, `off` |
| `GET /api/dreamview/sources` | `{ "displays": [{ "id", "name", "width", "height", "primary" }], "outputs": [{ "id", "name", "default" }], "inputs": [{ "id", "name", "default" }], "faults": { "displays", "outputs", "inputs" } }`. A list that the capture cannot read is empty, and `faults` gives its message. `faults` holds only the lists that failed |
| `GET /api/dreamview/permissions` | `{ "screen", "microphone", "system_audio" }`, each `granted`, `denied`, `undetermined` or `not_required` |
| `POST /api/dreamview/permissions/request` | `{ "kind": "screen" \| "microphone" \| "system_audio" }`. Opens the dialog of the system, and answers as `GET` when the user closes it |
| `GET /api/dreamview/preview` | A WebSocket, see [Preview](#preview) |
| `GET /api/dreamview/screen` | A WebSocket that takes the screen of a browser, see [Browser screen](#browser-screen) |

The status:

```json
{
  "state": "on",
  "mode": "screen",
  "lights": [
    { "device": "AA:BB:CC:DD:EE:FF:00:11", "name": "Desk", "state": "ok", "rate_hz": 10.0, "zones": 15 }
  ],
  "fault": null
}
```

| Key | Values |
| --- | ------ |
| `state` | `off`, `starting`, `on` or `failed` |
| `mode` | The mode of the run, or of the settings while `off` |
| `lights[].state` | `ok`, `unreachable` (the light did not answer, or its stream failed), `no_lan` (`config.yaml` does not enable `lan` for it) or `no_color` (its device file gives no segment channel and no `color` command over `lan`) |
| `lights[].rate_hz` | The rate of the open stream or of the `color` commands, or `null` |
| `lights[].zones` | The zone count of the stream, from the device file as [Streams](#streams) gives it, before and during a run. 1 for a light that takes `color` commands. `null` with `no_color` |
| `fault` | `{ "code", "message" }` while `failed`, else `null` |

While `off`, `lights` gives the lights that the `lights` setting can pick:
every light that takes colors over `lan`, and each light that the setting
names, in the room of `room` where it gives one. A start takes the lights
that the setting names, or all of them when it is empty. Studio saves an
empty list when every light is picked, and when the room changes. The codes of
`fault`:

| `code` | When |
| ------ | ---- |
| `permission` | The system refused the capture. `GET /api/dreamview/permissions` tells which permission |
| `unsupported` | The capture does not exist on this system or in this build |
| `no_device` | The display or the audio device of the settings is not there |
| `capture` | The capture failed for another reason |
| `no_lights` | No light opened, or every stream failed during the run |
| `room` | The room of the settings is not in `rooms.json`, or the room mapping of the mode finds no 3D layout for it |
| `lights` | The server cannot read the lights of `config.yaml` |
| `settings` | The server cannot write the mode to `dreamview.json` at the start |

A fault during the run closes every stream and puts each light back, as a
stop does.

`GET /api/events` sends the `dreamview` event at each change of the status,
with the status as its payload. A write of the settings sends `changed` with
`dreamview`.

## Ownership

DreamView owns every light from the start to the stop. A start:

1. Stops the Autopilot programs that run, then each player of Stage that
   plays or pauses. When it stopped a player, it waits 600 ms for those
   lights to take back their state.
2. Starts the capture.
3. Reads the state of each light, turns it on, sets its brightness to 100
   and opens its stream. The stream takes the rate, the zones and the
   gradient of [Streams](#streams).

While DreamView is `starting` or `on`, each route that sends to a light
answers 409 and `{ "error": "DreamView is on", "code": "dreamview" }`:

- `POST /api/apply`
- `POST /api/devices/{id}/identify`, `POST /api/ble/{endpoint}/identify`
- `PUT /api/basic-scenes/active`
- `POST /api/basic-scenes/{id}/play`
- each `POST` and `PUT` under `/api/player/`, except `POST /api/player/stop`
- `POST /api/autopilot/start`, `/play`, `/release`, `PUT /api/autopilot/level`

One middleware on `/api` makes the check. Autopilot and remote access send
through the same router, so a scheduled program and a remote action get the
409 too. Pads, presets and basic scenes send through `POST /api/apply`.

A stop closes each stream, then sends the brightness that the light had at
the start, and power off to a light that was off. The disarm of the stream
puts back the color of the light. A light that takes `color` commands gets
its color or its white temperature back before its brightness.

## Streams

A light opens one stream at the start, with these values from its device
file:

| Value | Source |
| ----- | ------ |
| Rate | 30 Hz in both modes: the screen capture and the frames. The `frame_rate` row of the device file for the zone count wins where it is lower |
| Zones | One zone where the device file gives a `measurements.segment_grid`, as a lamp of stacked rings. Else `measurements.reactive_zones` of the device file. Without it, the largest `frame_rate` row that keeps 10 Hz or more, and without a row, the zone count of the segment channel. A count that the unit renders as a smaller one, after `resolution_changepoints`, takes the smaller one |
| Gradient | The `default` of the `gradient` argument of the segment channel. No default: off |

A light with no segment channel over `lan` and a `color` command gets one
zone. The server sends the latest color of that zone as a `color` command, at
2 Hz or at the rate of the mode where that is lower. No device file measures a
sustained rate for this command, so 2 Hz is a choice. A color that holds is
sent again every 10 seconds, because nothing acknowledges a command. The
firmware of some lights fades to each new color, so an effect looks softer
there.

A light that streams one zone takes the same timing, in both modes, so that
every light of one zone moves alike. The server takes the newest color
twice a second and fades to it over 500 ms, at the rate of the stream. The
fade of the firmware is not measured, so the 500 ms is a choice. The
preview shows the colors that the stream sends.

`lights[].zones` gives this count. The grid, the room mapping and the
effects paint these zones, and the stream sends them as they are.

## Mapping

The screen capture is 4 pixels wide per grid column, from 160 to 512 pixels.
At each frame:

1. With `black_borders`, the server finds the black bars. A line is black
   when each channel of each pixel is at most 20. A bar takes at most a third
   of a side. An image with a black middle row keeps its whole area: it is a
   dark scene. Each edge of the picture moves by 1 % of the side at each new
   frame, so a flash of a dark scene does not move the zones at once.
2. Each zone takes the mean of its areas, inside the picture. A zone with no
   area is black.
3. The saturation moves each channel away from the gray of the same luma.
4. The smoothing mixes the new color with the last one. The server keeps the
   colors as unrounded numbers between frames.
5. The brightness of the settings scales the color, and the color goes to the
   stream.

### Grid

The image is cut in `cols` by `rows` cells. A cell feeds the zones `from` to
`to` of its `device`. A zone that more than one cell feeds takes the mean of
those cells.

### Room

The room mapping uses the 3D layout of the room in Stage (`stages.json`) and
its object of kind `screen` (`stage.md`). The width of the screen runs across
its `facing`, and the viewer stands in front of it. A room with no screen
takes a screen of 1.2 m by 0.7 m that faces the middle of the lights:

- `x` is the middle of the lights.
- `y` is the lowest `y` of the lights.
- The height of its center is the middle height of the lights, 1.2 m at most.

1. Each pixel of the room goes onto the plane of the screen: `u` runs from
   the left to the right of the viewer, `v` from the top to the bottom of
   the screen.
2. `u` and `v` are measured from the center of the screen, in shares of its
   width and height.
3. A pixel past an edge of the screen takes that edge.
4. The pixel samples a square of 8 % of the width and of the height around
   its point.

A zone takes the mean of the pixels that it covers. A light with more zones
than pixels gives one pixel to more than one zone. A light that the layout
does not place stays black.

## Browser screen

A server with no screen, such as a Raspberry Pi, reads the screen of a
browser. Studio sends it when `screen.display` is `browser`. The web version
offers this display, and the desktop app captures the screen itself:

1. At Start, the browser asks the user for a screen, a window or a tab.
2. Studio opens `GET /api/dreamview/screen`, then starts DreamView.
3. The server sends `{ "width", "fps" }` at the link and at each change. A
   `null` width asks for no frame. The width is the width of the capture
   (see `screen.grid.cols`).
4. The browser sends one binary message per frame: the width and the height
   as `u16` little-endian, then RGB8, row after row from the top. A side is
   1 to 512 pixels.

The mapping and the preview read these frames as they read a display of the
server. The server asks for no permission of its system.

One browser holds the link. A new link closes the one before with the code
1008, and so does a frame that breaks the layout. A start with no link
fails with `no_device`. A link that drops during a run is a fault that can
pass (see [Recovery](#recovery)): the lights go black and the run waits 30
seconds for the browser. When the user stops the share in the browser,
Studio stops DreamView.

A browser captures a screen only on `https` or on `localhost`, and a phone
browser does not. `govee-server` serves `http`, so a browser on another
computer of the network shares its screen only through the HTTPS
listener of `GOVEE_HTTPS_PORT` (see [`server.md`](server.md#serve-https-too)).
When the user picks the screen of the browser on a page over `http`, Studio
explains it and offers the HTTPS address of the same page.

## Recovery

A fault that can pass does not stop DreamView at once: a sleep of the
computer, a display that goes away, a capture that stops, a light that
leaves its channel.

- A capture that stops with a fault other than `permission` or `unsupported`
  puts every light to black. The server starts the capture again each second.
- A display that went away gives way to the main display until the next
  start. The `browser` display has no substitute: the server waits for the
  browser.
- A stream that fails closes. The server opens it again every 2 seconds.
- A gap of 5 seconds or more between two ticks counts as a sleep. The server
  closes every stream, starts the capture again and opens each stream again,
  which arms the channel of each light a second time.
- After 30 seconds without a result, the server stops with the last fault, or
  with `no_lights` when no light came back.

On macOS, a locked session puts every light to black in the screen mode. The
server reads the lock state twice a second, and the capture resumes at the
unlock. Other systems report no lock: a locked Windows desktop stops the
capture, which the first rule above covers.

## Music

### Analysis

The capture analyses the newest 2048 samples every 10 ms, as one mono
channel. A Hamming window and a transform give five ranges: 20 to 60 Hz, 60
to 250 Hz, 250 to 500 Hz, 500 to 2000 Hz and 2000 to 5000 Hz. The value of
a range is the sum of its magnitudes. The transform is scaled by
`1 / sqrt(n)` on the length of a 10 ms block, so that the value does not
change with the window. A quiet source, such as a microphone, takes a gain
that brings its loudest value of the last seconds to 4, 16 at most. A loud
source keeps a gain of 1.

A range hits when all these conditions are true:

- Its value is above 0.5.
- Its value is above `C * bias * mean`. `mean` is the mean of the range over
  the last 20 analyses (200 ms), and `C = -0.0025714 * variance +
  1.5142857` on the same analyses.
- `bias` is 1.15 for the two low ranges, then 1.1, 1.05 and 1.0.

A beat is an analysis where a range hits, 100 ms after the last beat at
least. Each range is then scaled from 0 to 1 against its lowest and highest
value of the last 20 analyses, in steps of 0.1. The energy of a beat starts
at 0. Each range that hits, low range first, takes the energy to the middle
of the energy and of its value. The result is in steps of 0.1. The method of
`C` is from F. Patin, "Beat Detection Algorithms" (2003).

The capture also gives 48 bands from 30 Hz to 16 kHz on a log scale and a
level, for the preview.

### Effects

An effect is a series of steps. A step draws a frame and waits. A wait is a
multiple of 1/64 s, 1/64 s at least, times the factor of `speed`. The music
mode sends the newest frame 30 times per second, so a light shows one step
in two or three. After 2 s with no beat, most effects show an idle
animation. A brightness is the value of the color in HSV: the hue and the
saturation stay, and 10% is the usual floor.

| `effect` | Does |
| -------- | ---- |
| `pulse` | Each beat takes the next palette color. The whole light rises to full, then falls to 10% in 1.5 times the steps. A beat during the fall starts the next rise from there. The rise takes `15 * (1 - energy)` steps. Idle: 10% |
| `level` | A meter from zone 0 along the palette. Each beat fills it to `zones * energy`, one step each 10 ms, then empties it, one step each 30 ms. The rise takes `100 * (1 - energy)` steps. Idle: the first fifth of the light breathes in the next color |
| `flash` | The zones in groups. Each beat lights some groups of one half of the light, at random, in the next palette color: up in `10 * (1 - energy)` steps, then down. An energy of 0.8 or more lights the whole light. Idle: the last group breathes |
| `keys` | Each group of zones holds a random palette color, new every 5 s at most. Each beat dips a third of the groups to 10% and back, in `15 * (1 - energy)` steps each way. Idle: the groups stay lit |
| `sweep` | The light in 1 to 4 groups. Each beat sweeps one group in turn in a random palette color, 60 ms per step. A group that swept keeps a glow for two beats. A beat during a sweep makes it faster. Idle: black |
| `bloom` | From the center, a main color grows over a background color that peaks at the center. Each beat shrinks the main color and grows the next one. Idle: the same cycle, slow |
| `glide` | Each step pushes the current palette color in at the start of the light, or at the center above 15 zones. Each beat takes the next color, and a louder beat makes the steps shorter |
| `mosaic` | Groups of zones in palette colors that differ from their neighbors. Each beat lights two or three groups to the energy, and they fade to a floor. A group takes a new color at the floor. After 1000 steps with no beat (about 16 s), the groups breathe low |
| `orbit` | A comet runs around the light. Each beat moves it 8 zones, makes its tail longer, and moves its colors one palette color on. With no beat, the tail gets shorter |
| `sparks` | Each beat lights a blob at a random free place, in the next palette color. The center flashes and the light spreads to the sides. After 1000 steps with no beat (about 16 s), the first five zones breathe in white |
| `ripple` | Each beat sends a comet from the start, or from the center above 15 zones, in the next palette color. A louder beat makes a longer comet and faster steps |
| `bounce` | Bright spots bounce from end to end over a gradient of the palette. A beat makes them fast, and they slow down to one zone each 90 ms |
| `chase` | Each beat lights the next zone in the next palette color, at 60% to 100% with the energy. The other zones fall to 12% in about 0.5 s and keep their color. Idle: one move each second |
| `ping_pong` | The two halves of the light in two palette colors. Each beat swaps them, takes the next pair of colors, and lifts the brightness, which falls back to 50%. Idle: one swap each second |
| `rotate` | The palette as a loop along the light. Each beat turns it one zone on and lifts the brightness, which falls back to 60%. Idle: one turn each second |

`chase`, `ping_pong` and `rotate` change once per beat at most, and hold
between two beats. A light that takes `color` commands follows them: see
[Room in music](#room-in-music).

`sensitivity` scales the step count of `pulse`, `level`, `flash` and
`keys`. The other effects keep fixed step counts.

A light of one zone takes one effect, whatever `effect` is: a lamp of
stacked rings, or a light that takes `color` commands. The effects above move
along the zones, and one zone shows them as jumps of color. On this light:

- Each beat starts a fade to the next palette color. The color changes once
  in 48 steps at most (about 0.75 s), times the factor of `sensitivity`.
- The fade takes about 0.75 s. A beat lifts the brightness to between 76% and
  100% with the energy, and it falls back to 55%.
- After 2 s with no beat, the light fades to the next palette color every
  4 s, in about 3 s.
- A light that streams its zone takes the timing of a light that takes
  `color` commands: see [Streams](#streams).

### Room in music

With `music.mapping` at `room`, the effect runs once, on a strip, and not
on each light. The 3D layout of the room gives each zone of a light its
place on the strip. The screen of the room has no part in it.

1. A zone takes the mean position of the pixels that it covers.
2. `music.direction` gives the zone a value:

   | `direction` | Value | Strip |
   | ----------- | ----- | ----- |
   | `width` | `x` | 32 zones |
   | `depth` | `y` | 32 zones |
   | `height` | `z`, from the floor up | 32 zones |
   | `radius` | The distance on the floor from the center of the lights | 15 zones |
   | `around` | The angle on the floor about the center of the lights, from the direction of `x`, counterclockwise seen from above | 32 zones, a full turn |

3. On a line, the lowest value of every zone is zone 0 of the strip, and
   the highest is the last zone. When all values are less than 1 cm apart,
   every zone takes the middle zone. `around` gives each zone its share of
   a full turn.

The center of the lights is the middle of the box around every zone on the
floor plane. `radius` takes 15 zones because `glide` and `ripple` start at
the middle of a light of more zones: on 15 zones, they start at the center
of the lights.

| `direction` | Does |
| ----------- | ---- |
| `auto` | `around` when the lights surround the room: the shorter side of their box on the floor is 1.5 m at least and 0.6 of the longer side at least. Else the longest of `width`, `depth` and `height` |
| `random` | Each line that gives the lights 1 cm or more apart, and `width` when none does. Every 32 beats, another of them at random |

With `chase`, `ping_pong` or `rotate`, the strip has one zone per light of
one zone, in the order of these lights along the line. Lights less than
1 cm apart share a zone. Every zone shows the zone of the nearest of these
lights, so that the zones of a strip go with the lights around them. With
fewer than two lights of one zone, each zone of the room takes a zone of
the strip. A light that takes a new color twice a second shows each step
of these effects.

A light that the layout does not place stays black. A light of one zone
keeps the timing of a light that takes `color` commands, as in the mapping
by light. The effects keep their timing, so the zone count sets the time
that a wave takes to cross the room. The counts, the thresholds of `auto`
and the 32 beats of `random` are choices, not measurements.

## Preview

`GET /api/dreamview/preview` is a WebSocket. The server sends one JSON text
message about each 100 ms while the client watches a source or DreamView is
on. With no `watch` and DreamView off, it sends one message with every field
empty, then nothing until the next `watch` or until DreamView turns on:

```json
{
  "screen": { "width": 160, "height": 90, "rgb": "<base64 of RGB8, row by row>" },
  "bands": [0.1, 0.4],
  "level": 0.5,
  "beats": 42,
  "lights": { "AA:BB:CC:DD:EE:FF:00:11": ["#ff0044", "#00ccff"] }
}
```

The client sends `{ "watch": ["screen", "audio"] }` to choose what the server
captures for it. `screen` is `null` without `screen` in `watch`, and `bands`,
`level` and `beats` are `null` without `audio`. While DreamView is on in the
same mode, the preview shows what the engine reads. Else the server starts a
capture of its own for the connection, and stops it when the client leaves.
A capture that fails gives `null` until the next `watch`. `lights` gives the
last colors of each light while DreamView is on, and is empty while it is
off. The screen is at most 160 pixels wide. The server leaves out `screen`
when the image did not change since its last message to that client: the
client keeps the last screen. A new `watch` sends the screen again. `bands` are the bands times
a gain of `music.sensitivity`, at most 1: 0.25 at 0, 1 at 50, 4 at 100.
