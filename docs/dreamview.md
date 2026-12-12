# DreamView

DreamView streams colors to the lights over `lan`, at the rate of each light.
It has two modes:

- `screen`: the colors of a display of this computer, mapped to the zones of
  the lights.
- `music`: an effect that follows the sound of an output or of an input.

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
crates/capture         screen and audio capture, analysis, permissions
```

The server reads the capture through the `Sources` trait of
`src/dreamview/source.rs`. The adapter `src/dreamview/capture.rs` connects
the capture crate to it when the `capture` feature is on (the default). A
build without the feature answers `unsupported` on each start.

The screen capture of Windows and the audio analysis come from
[govee-mirror](https://github.com/Replica-/govee-mirror) by Replica-, under
the MIT license. `crates/capture/README.md` gives the files.

On macOS, the system audio comes with the Screen Recording permission, and
the app must restart after the user gives it. The minimum version is macOS
14.2.

The server sends over `lan` alone. A light that does not enable `lan`, or
that has no segment channel over `lan`, shows in the status with its reason
and receives nothing.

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
    "fps": 30,
    "saturation": 1.3,
    "smoothing": 0.4,
    "black_borders": true
  },
  "music": {
    "source": { "kind": "output", "id": null },
    "effect": "spectrum",
    "sensitivity": 50,
    "palette": ["#ff0044", "#00ccff"],
    "speed": 50
  }
}
```

| Key | Values |
| --- | ------ |
| `version` | `0.1.0`. Another version gets 400 and asks for an update of `govee-server` |
| `mode` | `screen` or `music`. A start writes the mode of its request here |
| `lights` | Device IDs. Empty: every light of `config.yaml` that has a segment channel over `lan` |
| `room` | A room ID of `rooms.json`, or `null` for every room. `DreamView` takes the lights of the room alone, in both modes. The room mapping takes this room, so it needs one |
| `brightness` | 0 to 100, for every light |
| `light_brightness` | 0 to 100 by device ID. A light with no entry takes 100. A light takes `brightness` times its own value |
| `screen.display` | A display ID of `GET /api/dreamview/sources`, or `null` for the main display |
| `screen.mapping` | `grid` or `room` |
| `screen.grid.cols` | 1 to 96 |
| `screen.grid.rows` | 1 to 54 |
| `screen.grid.cells` | Each cell is `{ "col", "row", "device", "from", "to" }`. `col` and `row` count from 0 and stay inside the grid. `from` and `to` are zone indexes from 0, inclusive, and `from` is at most `to` |
| `screen.fps` | 5 to 60 frames per second |
| `screen.saturation` | 1.0 to 2.0. 1.0 keeps the colors |
| `screen.smoothing` | 0 to 0.95: the share of the last color that a zone keeps at each frame |
| `screen.black_borders` | `true` ignores black bars around the picture |
| `music.source.kind` | `output` (the sound that this computer plays) or `input` (a microphone) |
| `music.source.id` | A device ID of `GET /api/dreamview/sources`, or `null` for the default device |
| `music.effect` | `spectrum`, `pulse`, `energy`, `wave` or `flash` |
| `music.sensitivity` | 0 to 100. 50 keeps the input level, 0 divides it by 4, 100 multiplies it by 4 |
| `music.palette` | 1 to 8 colors, `#rrggbb` |
| `music.speed` | 0 to 100 |

A value out of range gets 400 with the name of the field. The server does not
clamp a value. A zone index past the last zone of a light has no effect: the
zone count comes from the device file and from the stream.

A change of the settings while DreamView is on applies at the next frame. A
change of `display`, of `fps` or of `music.source` starts the capture again.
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
| `lights[].state` | `ok`, `unreachable` (the light did not answer, or its stream failed), `no_lan` (`config.yaml` does not enable `lan` for it) or `no_segments` (its device file gives no segment channel over `lan`) |
| `lights[].rate_hz` | The rate of the open stream, or `null` |
| `lights[].zones` | The zone count of the stream, or of the device file before a start. `null` with no segment channel |
| `fault` | `{ "code", "message" }` while `failed`, else `null` |

While `off`, `lights` gives the lights that a start would take. The codes of
`fault`:

| `code` | When |
| ------ | ---- |
| `permission` | The system refused the capture. `GET /api/dreamview/permissions` tells which permission |
| `unsupported` | The capture does not exist on this system or in this build |
| `no_device` | The display or the audio device of the settings is not there |
| `capture` | The capture failed for another reason |
| `no_lights` | No light opened, or every stream failed during the run |
| `room` | The room of the settings is not in `rooms.json`, or the room mapping finds no 3D layout for it |
| `lights` | The server cannot read the lights of `config.yaml` |

A fault during the run closes every stream and puts each light back, as a
stop does.

`GET /api/events` sends the `dreamview` event at each change of the status,
with the status as its payload. A write of the settings sends `changed` with
`dreamview`.

## Ownership

DreamView owns every light from the start to the stop. A start:

1. Stops the Autopilot programs that run, then each player of Stage that
   plays or pauses, and waits 600 ms for those lights to take back their
   state.
2. Starts the capture.
3. Reads the state of each light, turns it on, sets its brightness to 100
   and opens its stream. The stream takes the rate, the zones and the
   gradient of [Streams](#streams).

While DreamView is `starting` or `on`, each route that sends to a light
answers 409 and `{ "error": "DreamView is on", "code": "dreamview" }`:

- `POST /api/apply`
- `POST /api/devices/{id}/identify`, `POST /api/ble/{endpoint}/identify`
- `PUT /api/basic-scenes/active`
- each `POST` and `PUT` under `/api/player/`, except `POST /api/player/stop`
- `POST /api/autopilot/start`, `/play`, `/release`, `PUT /api/autopilot/level`

One middleware on `/api` makes the check. Autopilot and remote access send
through the same router, so a scheduled program and a remote action get the
409 too. Pads, presets and basic scenes send through `POST /api/apply`.

A stop closes each stream, then sends the brightness that the light had at
the start, and power off to a light that was off. The disarm of the stream
puts back the color of the light.

## Streams

A light opens one stream at the start, with these values from its device
file:

| Value | Source |
| ----- | ------ |
| Rate | The frame rate of the mode: `screen.fps`, or 30 Hz in `music`. The `frame_rate` row of the device file for the zone count wins where it is lower |
| Zones | `measurements.reactive_zones` of the device file. Without it, the largest `frame_rate` row that keeps 10 Hz or more, and without a row, the zone count of `lights[].zones` |
| Gradient | The `default` of the `gradient` argument of the segment channel. No default: off |

The engine maps the zones of `lights[].zones`, and each stream sends the
mean of the runs of those zones. A change of `screen.fps` while DreamView
is on applies to the streams at the next start.

## Mapping

The screen capture is 4 pixels wide per grid column, from 160 to 512 pixels.
At each frame:

1. With `black_borders`, the server finds the black bars. A line is black
   when each channel of each pixel is at most 20. A bar takes at most a third
   of a side. An image with a black middle row keeps its whole area: it is a
   dark scene.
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
takes a screen of 1.2 m by 0.7 m at the middle of the wall at `y` = 0, which
faces the middle of the lights.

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

## Music

The music mode runs at 30 frames per second. The capture gives 48 bands
from 30 Hz to 16 kHz on a log scale, a level, a bass level and a count of
onsets. `sensitivity` scales each of these inputs. `speed` scales the motion.
The palette runs along a light from zone 0, or around it for `wave`.

| `effect` | Does |
| -------- | ---- |
| `spectrum` | The bands spread over the zones, low bands at zone 0. A zone takes the mean of its bands as its brightness |
| `pulse` | The whole light flashes at each onset, in the next color of the palette, then fades. The bass keeps a low floor |
| `energy` | A meter that fills from zone 0 with the level. It rises at once and falls at the speed |
| `wave` | The palette travels along the zones. The level moves it faster and makes it brighter |
| `flash` | Each onset lights a group of a quarter of the zones, at random, in a color of the palette. The group fades |

## Preview

`GET /api/dreamview/preview` is a WebSocket. The server sends one JSON text
message about each 100 ms while the client is connected, with DreamView on or
off:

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
off. The screen is at most 160 pixels wide. `bands` are the bands times
the gain of `music.sensitivity`, at most 1: the input that the effects
take.
