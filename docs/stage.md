# Stage

Stage plays a light scene in sync with a music track, over the lights of a
room. The user places the lights of a room in 3D, imports tracks and effects
in the Library, and edits a scene on a timeline while it plays.

This page is the contract between the parts: the file formats, the effect
interface, the HTTP API and the player. Each part follows it. A change to a
format changes this page first.

## Scope

Studio is a viewer and a manual editor. Studio does not analyse audio and
does not compose a scene. An external tool makes the music data and the first
version of a scene. Studio imports the result.

Studio ships no effect. The user imports each effect as a WebAssembly module.

## Parts

```
apps/studio  Library page, Stage page (Layout, Scene)
     │  HTTP + WebSocket
crates/server  work folder, /api/stages, /api/library, /api/player
     │          plays the audio, drives the streams over lan
     │          src/stage/: scene model, room pixels, music data,
     │          compositing, effect host (wasmi). No I/O: the routes give
     │          it bytes and times.
crates/stage-fx  the guest SDK: an effect crate compiles to wasm32 with it
```

The scene engine is the `stage` module of `crates/server`, and its API is
not stable. `crates/stage-fx` is published as `govee-toolkit-stage-fx`. An
effect author builds against it outside the repository, and the effect
modules go in the work folder, never in the repository. The server crate
cannot be that SDK: it does not compile to `wasm32`. Neither crate holds
protocol logic. The server sends frames through `SegmentStream` and the facade of
`govee-toolkit`.

The server decodes mp3, wav, flac, ogg and m4a with `symphonia`. It carries
MPL-2.0, and its source is on crates.io.

The player sends over `lan` alone. A light of the room that does not enable
`lan` shows in the preview and receives nothing. The player reports it.

## Storage

Two places hold the files:

| Place | Holds |
| ----- | ----- |
| The configuration folder | `config.yaml`, `rooms.json`, `stages.json`, `studio.json` |
| The work folder | Tracks, scenes and effects: the files of the user |

The work folder is `~/Documents/Govee Studio` by default, on every platform
(the documents folder of the system). The setting `work_folder` changes
it. The server keeps it in the `server` part of `studio.json`, beside the
sharing switch, so only a client on this machine can change it. A backup
carries it, and a reset of the settings keeps it. The server creates the
folder at the first write. A backup does not carry the work folder.

```
<work folder>/
  tracks/<track id>/
    track.json
    audio.<ext>           mp3, wav, flac, ogg or m4a
    music.json
    scenes/<scene id>.json
  effects/<module id>.wasm
```

An id is lowercase ASCII letters, digits and `-`, 1 to 64 characters. The
server makes the id of a track or a scene from its name, and adds `-2`,
`-3` on a clash. The id of an effect module is the `id` of its manifest,
because a layer names `<module id>/<effect id>`. An import of a module id
that exists fails, unless it asks to replace the module.

## `stages.json`

The 3D layout of a room. One entry per room of `rooms.json`, keyed by the
room id. An entry goes when its room leaves `rooms.json`. A backup carries
`stages.json`, and a reset of the devices clears it. A room without an entry has no layout yet. The layout does not list
which lights are in the room: `rooms.json` does. A light of the room without
a position is "to place". A position of a light that left the room stays in
the file and does not show.

```json
{
  "version": "0.1.0",
  "stages": [
    {
      "room": "living-room",
      "size": [4, 3.5, 2.5],
      "objects": [
        { "id": "sofa-1", "label": "sofa", "color": "#6f7a8c",
          "position": [0.95, 1.3, 0], "size": [2, 0.9, 0.85] }
      ],
      "lights": [
        { "device": "1C:8B:C4:A2:C0:46:64:6E", "position": [2.8, 2.2, 0.85],
          "up": [0, 0, 1], "facing": [0, 1, 0] },
        { "device": "D4:AD:D4:AD:FC:7F:6B:AF",
          "path": [[1.5, 3.5, 0], [1.5, 3.25, 0]] }
      ]
    }
  ]
}
```

Units are metres. The origin is a floor corner. `x` runs along the width, `y`
along the depth, `z` up. `position` of an object is its corner nearest to the
origin. A lamp carries `up` and `facing`. A strip carries `path`, the joints
of its chain, 25 cm apart, and the first joint is segment 1.

### Pixels

The `stage` module turns a layout into pixels, one per zone that the device
streams. Each pixel has `pos` (metres), `u` (0 to 1 along the fixture), `h`
(0 to 1 up a lamp), `angle` (radians about a lamp), `ring`, `col`, `kind`,
`light` (the device id) and `seed` (its index in the room).

| `kind` | When | Pixels |
| ------ | ---- | ------ |
| `bulb` | The family is a bulb, or the device file gives no native pixel count | One |
| `lamp` | `measurements.segment_grid` is set and the light has `position` | The grid, in ring order, `segment_chain` and `zone_0_end` applied |
| `strip` | The light has `path` | `native_pixels`, spread evenly along the path |
| `point` | Any other | `native_pixels`, all at `position` |

The lamp geometry (radius 0.06 m, height 0.28 m) is an estimate, not in a
device file. Only the look of a spatial effect on the lamp depends on it.

## `track.json`

```json
{ "version": 1, "title": "caliente", "audio": "audio.mp3", "duration": 167.523 }
```

## `music.json`

The music data that an external tool computes. Every time is in seconds from
the start of the audio. A missing optional key reads as empty.

| Key | Type | Required |
| --- | ---- | -------- |
| `version` | `1` | yes |
| `duration` | seconds | yes |
| `fps` | frames per second of `series` | yes |
| `tempo` | BPM | yes |
| `key` | `{ tonic, pitch_class, mode, confidence }` | no |
| `beats`, `downbeats` | `[t, ...]` | yes |
| `sections` | `[{ start, end, label }]` | no |
| `series` | `{ <band>: [0-255, ...] }`, one value per frame. Bands: `sub`, `bass`, `lowmid`, `mid`, `high`, `rms`, `centroid`, `voice`. `spectrum` is `[[0-255, ...], ...]`, one array per band | `rms` yes |
| `chroma` | `[[12 values 0-255], ...]`, one per beat | no |
| `events` | `{ <kind>: [[t, strength 0-1], ...] }`, for example `kick`, `snare`, `hat` | no |
| `notes` | `{ <stem>: [[t0, t1, midi, amplitude], ...] }`, by start | no |
| `words` | `[{ t0, t1, end, text, p }]`, `text` lowercase without punctuation | no |

The engine adds two kinds of event: `beat` from `beats` and `bar` from
`downbeats`. It scales the strength of a `kick` by the low end at its time:
`s * min(1, 2.2 * max(sub, bass))`.

## Scene

`scenes/<scene id>.json`. A scene belongs to one track and targets one room.

```json
{
  "version": 1,
  "name": "caliente",
  "room": "living-room",
  "offset_ms": 0,
  "master": { "gain": 1, "gamma": 1.3, "attack": 0.07, "release": 0.18 },
  "palettes": [{ "from": 0, "fade": 2, "stops": ["#00c2b8", "#0050ff"] }],
  "cycle": ["1C:8B:C4:A2:C0:46:64:6E"],
  "lights": {
    "1C:8B:C4:A2:C0:46:64:6E": { "zones": 33, "rate_hz": 20, "zoom": 5 }
  },
  "rows": [{ "id": "lamp", "label": "lamp" }],
  "layers": [
    {
      "id": "l12",
      "row": "lamp",
      "effect": "poc/flame",
      "from": 32.04, "to": 47.53, "fade": [0.3, 0.3],
      "params": { "by": "bass", "low": 0.2, "high": 0.9 }
    }
  ]
}
```

### Top level

| Key | Meaning | Default |
| --- | ------- | ------- |
| `offset_ms` | Moves the lights later (+) or earlier (-) against the sound | `0` |
| `master` | `gain`, `gamma`, and the per-pixel low-pass: `attack` and `release`, time constants in seconds | as above |
| `palettes` | A timeline: from `from`, the palette crosses to `stops` in `fade` seconds | `["#ff2a6d", "#7b2cff", "#05d9e8"]` |
| `cycle` | Device ids that an effect walks, for example the origin of a ripple | every light of the room |
| `lights.<id>` | `gain`, `zoom` (spreads the pixels of a light about its center for the effects, 5 for a lamp), `attack`, `release`, `brightness` (1-100), `rate_hz` (30), `gradient` (off), `zones` (a count, or `[{ from, zones }]`) | |
| `rows` | The rows of the timeline, in order. A row has no effect on the render | one row per layer |

### Layer

| Key | Meaning | Default |
| --- | ------- | ------- |
| `id` | Unique in the scene | |
| `row` | The row id | |
| `effect` | `<module id>/<effect id>` | |
| `from`, `to` | Seconds | `0`, the end |
| `fade` | Fade in and out in seconds, a number or `[in, out]` | `1` |
| `opacity` | 0 to 1 | `1` |
| `blend` | `screen`, `add`, `max`, `over` | `screen` |
| `sharp` | Skips the low-pass, and screens onto the smoothed result | `false` |
| `kinds` | Pixel kinds that the layer paints | the default of the effect |
| `only` | Device ids that the layer paints | all |
| `palette` | Stops, or a palette timeline as `palettes` | the scene palette |
| `mod` | `{ by, floor, gain, attack, release }`: the opacity follows a band, as `floor + gain * level`. `attack` and `release` are rates per second (30 and 3) | none |
| `duck` | `{ words, add, depth, release }`: the layer dims by `depth` (0.6) while a word of `words` (`\|`-separated) or a span `[t0, end]` of `add` sounds, and `release` (0.6 s) after | none |
| `params` | The parameters of the effect, checked against its manifest | the manifest defaults |

A layer that names a light that is not in the room paints nothing. A layer
whose effect is not imported is shown in the timeline with a warning, and
renders nothing.

### Render

For each frame at time `t`, the `stage` module:

1. Computes the envelope of each layer from `from`, `to`, `fade` and
   `opacity`, then applies `mod` and `duck`.
2. Asks each active effect for its colors, linear RGB 0 to 1, or none for a
   pixel.
3. Blends each color into the buffer: `screen` is `1 - (1 - a)(1 - b)`, `add`
   is `a + b`, `max`, and `over` is `a + (c - a) * o`.
4. Applies the low-pass per pixel: `shown += d * (1 - exp(-dt / tc))`, with
   `tc` the attack when `d > 0`, the release otherwise.
5. Screens the `sharp` buffer on top, applies the gain, and converts to a byte
   with `round(255 * x^(1 / gamma))`.

The engine holds the state of its effects. A seek backward recreates them.

## Effects

An effect module is a `.wasm` file built against `crates/stage-fx`. One module
holds one or more effects. The host is `wasmi`. The host gives each call a
fuel budget and each module a memory limit. An effect that runs out of fuel or
traps stops for the rest of the playback, and the player reports it.

### Manifest

The module exports its manifest as JSON:

```json
{
  "abi": 1,
  "id": "poc",
  "name": "POC effects",
  "version": "1.0.0",
  "effects": [
    {
      "id": "flame",
      "name": "Flame",
      "kinds": ["lamp", "strip"],
      "params": [
        { "key": "by", "type": "band", "default": "bass" },
        { "key": "low", "type": "number", "default": 0.2, "min": 0, "max": 1, "step": 0.01 },
        { "key": "on", "type": "event", "default": "beat" },
        { "key": "color", "type": "color", "default": 0 }
      ]
    }
  ]
}
```

| `type` | Value |
| ------ | ----- |
| `number` | A number, inside `min` and `max` |
| `integer` | An integer, inside `min` and `max` |
| `bool` | `true` or `false` |
| `enum` | One of `options` |
| `color` | `#rrggbb`, or a position 0 to 1 in the palette |
| `colors` | A list of `color` |
| `band` | A band of `series` |
| `event` | An event kind, or `[[t, strength], ...]`, or `{ words, add }` |
| `times` | `[[t0, t1], ...]` |
| `light` | A device id, `center`, `cycle`, or `[x, y, z]` |
| `vector` | `[x, y, z]` |
| `json` | Any JSON value. The inspector shows a text field |

The inspector of Stage builds its controls from the manifest. The host
refuses a parameter that the manifest does not declare, or a value outside its
range, and the layer renders nothing.

### Interface

`crates/stage-fx` defines the `Effect` trait and the `export!` macro. An
effect crate has `crate-type = ["cdylib"]` and builds with `cargo build
--release --target wasm32-unknown-unknown`. It calls `export!` once, with the
module id, name, version and the list of its effects.

The guest receives its pixels once, at creation. For each frame, the guest
receives the frame state and writes one color per pixel, or none. Events,
notes and words are host calls: the guest asks for a range, and the music
data stays in the host once.

The ABI is versioned by `abi` in the manifest. The host refuses a module with
an `abi` that it does not know. This section is `abi: 1`.

Every number is little endian. An offset or a length is an `i32` that the
host reads as unsigned. A pair "packed" in an `i64` holds the offset in the
high 32 bits and the length in the low 32 bits.

#### Exports

| Export | Signature | Action |
| ------ | --------- | ------ |
| `memory` | memory | The linear memory. The host reads and writes it at the offsets that the exports give |
| `stage_manifest` | `() -> i64` | The manifest JSON, packed |
| `stage_inbox` | `(len) -> i32` | Makes room for `len` bytes, and returns their offset. The host writes each request there |
| `stage_create` | `(effect, params_len, ctx_len, pixels) -> i32` | Creates the effect at index `effect` of the manifest from the inbox. Returns a handle, 0 or more, or an error code |
| `stage_frame` | `(handle, len) -> i32` | Reads `len` bytes of frame state from the inbox, and fills the output. Returns 0, or an error code |
| `stage_output` | `(handle) -> i32` | The offset of the output of the handle |
| `stage_drop` | `(handle)` | Frees the handle |
| `stage_error` | `() -> i64` | The text of the last error, packed |

The error codes: -1 the request does not decode, -2 no effect at that index,
-3 the effect refused its creation (the text is in `stage_error`), -4 an
unknown handle or a short frame state.

#### Imports

The host gives three functions in module `stage`. A module that imports
anything else fails at the load.

| Import | Signature | Answer |
| ------ | --------- | ------ |
| `events` | `(kind, kind_len, t0: f64, t1: f64, out, cap) -> i32` | The events of `kind` in `(t0, t1]`, 16-byte records |
| `notes` | `(stem, stem_len, t0: f64, t1: f64, out, cap) -> i32` | The notes of `stem` that sound at some time in `[t0, t1]`, 24-byte records |
| `words` | `(pattern, pattern_len, t0: f64, t1: f64, out, cap) -> i32` | The words that sound at some time in `[t0, t1]` and match `pattern`, 32-byte records |

The first two arguments give a UTF-8 text in the memory of the guest. The
host writes `cap` records at most at `out`, and returns the full count. When
the count is above `cap`, the guest calls again with a larger buffer.
`pattern` holds `|`-separated words, each matched whole and without case. An
empty pattern matches every word.

#### Records

A pixel, 48 bytes:

| Bytes | Content |
| ----- | ------- |
| 0-11 | `pos`, 3 f32, metres, after `zoom` |
| 12-23 | `u`, `h`, `angle`, f32 |
| 24-27, 28-31 | `ring`, `col`, u32 |
| 32-35 | `kind`, u32: 0 `bulb`, 1 `lamp`, 2 `strip`, 3 `point` |
| 36-39 | `light`, u32: the index of the light in `lights` of the context |
| 40-43 | `seed`, u32: the index of the pixel in the room |
| 44-47 | 0 |

An event, 16 bytes: `t` f64, `strength` f32, `index` u32 (its index in its
kind). A note, 24 bytes: `t0` f64, `t1` f64, `midi` f32, `amplitude` f32. A
word, 32 bytes: `t0` f64, `t1` f64, `end` f64, `p` f32, `index` u32 (its
index in `words`). The text of a word stays in the host.

#### Creation

For each layer, the host makes one instance of the module, with its own
memory. It writes three parts in a row in the inbox, then calls
`stage_create` with their sizes:

1. The params JSON: an object with every parameter of the manifest. The host
   checked each value and filled each default.
2. The context JSON: `bounds` (`lo`, `hi`, `center`, before `zoom`),
   `lights` (`id`, `kind`, `center`, `pixels`, in room order), `cycle`,
   `layer` (`from`, `to`, the end of the track when the layer gives none),
   and `music` (`duration`, `tempo`, `period`, `key`, `sections`).
3. The pixel records of the pixels that the layer paints, in room order.

#### Frame state

The host writes the frame state in the inbox, then calls `stage_frame`:

| Bytes | Content |
| ----- | ------- |
| 0-7, 8-15 | `t`, `dt`, f64, seconds. `dt` is 0.001 to 0.25 |
| 16-19, 20-23 | `period` (seconds per beat), `tempo` (BPM), f32 |
| 24-55 | The bands at `t`, 8 f32 0 to 1: `sub`, `bass`, `lowmid`, `mid`, `high`, `rms`, `centroid`, `voice` |
| 56-67 | The beat grid: `index` i32, `phase` f32, `total` f32 |
| 68-79 | The bar grid, the same layout |
| 80-127 | The chroma of the current beat, 12 f32, C first |
| 128-131 | The palette mix, f32: 1 shows the current palette alone |
| 132-135, 136-139 | The stop counts of the current and of the previous palette, u32 |
| 140-143 | The band count of the spectrum, u32 |
| 144- | The stops, 3 f32 each in linear RGB: the current palette, then the previous one. Then the spectrum, f32 |

#### Output

The output of a handle holds 4 + 16 bytes per pixel: the alpha, f32, then
`r`, `g`, `b`, `w` f32 for each pixel of the creation, in the same order. A
pixel with `w` at 0 or below is left. The alpha multiplies the opacity of the
layer, and 0 or below skips the frame. The host reads the output after each
`stage_frame`.

#### Budgets

Each call gets a fuel budget: 500 million units for `stage_manifest` and
`stage_create`, 50 million for `stage_frame`. One unit is about one
instruction. Each instance gets 64 MiB of memory at most. A trap, a panic of
the guest, or a call that runs out of fuel stops the layer for the rest of the
playback, and the player reports it. A seek backward creates the other
effects again.

## HTTP API

All the routes are under `/api`, as the other routes of the server. After a
change, the server sends on `/api/events` a `changed` event with `what`
`stages` or `library`, and a `player` event that carries the state of the
player. The README of `crates/server` gives each route in full: the
bodies, the answers and the errors.

| Route | Action |
| ----- | ------ |
| `GET /stages`, `PUT /stages/{room}`, `DELETE /stages/{room}` | The layouts of `stages.json` |
| `GET /stages/{room}/pixels` | `{ "pixels": [...] }`: the pixels of the room, as the engine sees them |
| `GET /library` | Tracks (with their scenes) and effect modules (with their manifests) |
| `POST /library/tracks` | Multipart: `audio` (mp3, wav, flac or ogg), `music` (`music.json`), optional `title` (the name of the audio file by default) and `scene` files |
| `GET /library/tracks/{track}/audio` | The audio file, with range requests |
| `GET /library/tracks/{track}/music` | `music.json` |
| `DELETE /library/tracks/{track}` | Moves the folder to the trash of the system |
| `GET /library/tracks/{track}/scenes/{scene}` | The scene |
| `PUT /library/tracks/{track}/scenes/{scene}` | Writes a scene that exists, after a check |
| `POST /library/tracks/{track}/scenes` | Creates a scene from a scene or `{ "name", "room" }`, or copies one with `{ "from": "<scene id>" }` |
| `DELETE /library/tracks/{track}/scenes/{scene}` | Moves the scene to the trash |
| `POST /library/effects` | Body: the `.wasm` file. Checks the manifest. `?replace=true` replaces a module with the same id |
| `GET /library/effects/{module}` | The `.wasm` file, to export it |
| `DELETE /library/effects/{module}` | Moves the module to the trash |
| `GET /player` | The state of the player |
| `POST /player/load` | `{ track, scene }`: loads, opens nothing yet |
| `POST /player/play`, `POST /player/pause`, `POST /player/stop` | Starts, holds, or stops and closes the streams |
| `POST /player/seek` | `{ t }`, from 0 to the duration |
| `PUT /player/scene` | A scene of the loaded room to render from now, without a write: the live edit |
| `PUT /player/output` | `{ lights: bool, audio: bool }`, each optional: preview only, or the lights too. Both are on at start |
| `GET /player/ws` | WebSocket: the preview |

### The preview

`/player/ws` sends a binary message for each preview frame, at most 30 a
second:

| Bytes | Content |
| ----- | ------- |
| 0-3 | `GSF1` |
| 4-11 | `t`, the time of the frame, f64 little endian, in seconds |
| 12-15 | The pixel count, u32 little endian |
| 16- | RGB, 3 bytes per pixel, in the order of `GET /stages/{room}/pixels` |

It sends a text message as JSON at the start and for each change of state.
`GET /player` answers the same record:

```json
{ "state": "playing", "t": 12.3, "duration": 167.523, "track": "caliente",
  "scene": "caliente", "room": "living-room",
  "output": { "lights": true, "audio": true },
  "faults": [{ "light": "1C:8B:C4:A2:C0:46:64:6E", "effect": null, "error": "..." }] }
```

`state` is `empty` (nothing loaded), `stopped`, `playing` or `paused`.

## Player

One player per server. The clock is the position of the audio output, so the
lights follow the sound and not the reverse.

1. `load`: reads the track, the music data and the scene, builds the pixels of
   the room, and creates the effects.
2. `play` with the lights on: powers each light, sets its brightness, and
   opens one `SegmentStream` per light that has segments, at the zone count
   and the rate of the scene (the clean rate of the device file when it is
   lower). Paints black at once, holds black for the lead-in, then starts the
   audio.
3. Each tick renders the frame for the audio position minus `offset_ms`,
   so that a positive offset moves the lights later, and sends it. A bulb receives a color some time before each beat, so that its
   own fade lands on the beat, at most one each 0.45 s.
4. `stop`: holds black, closes the streams, and puts each bulb back in the
   state that it had before `play`.

A light that fails to open its stream shows as a fault, and the other lights
go ahead. A stream that fails during the playback stops for that light only.

Studio, the Library and the Stage page, and the mobile view, send the same
commands. The audio plays on the computer that runs the server.

## Studio

### Library

Segments: All, Tracks, Scenes, Effects. A track shows its title, duration and
scenes. A scene shows its room and has Play and Edit (opens Stage). Import
takes an audio file and a `music.json`, or a folder that holds them and a
scene. An effect module shows its effects, and has Export and Delete. The
player bar at the bottom of the shell shows the scene that plays, the time,
and Play, Pause and Stop.

### Stage

A room selector (the rooms of `rooms.json`) and two modes:

- **Layout**: the 3D editor. An isometric view of the room, blocks for the
  furniture, the place tool, the joints of a strip, the turn of a lamp. The
  lights of the room that have no position are in a list "to place". Undo,
  redo, and a save 400 ms after each change.
- **Scene**: the list of the scenes of the room, the 3D view with the preview
  frames, the inspector of the selected layer, and the timeline. The timeline
  shows a ruler, the sections of the music, the level of the audio, and one
  row per `rows` entry. A layer is a clip: drag it, drag its edges, add one,
  delete one. Each edit goes to `PUT /player/scene` at once, and to the file
  400 ms after the last edit.

Stage needs a desktop screen. A phone can play a scene.
