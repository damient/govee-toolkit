# Stage

Stage plays a light scene in sync with a music track, or for a duration with
no music, over the lights of a room. The user places the lights of a room in
3D, imports tracks and effects in the Library, and edits a scene on a timeline
while it plays.

This page is the contract between the parts: the file formats, the effect
interface, the HTTP API and the player. Each part follows it. A change to a
format changes this page first.

## Scope

Studio is a viewer and a manual editor. Studio does not analyse audio and
does not compose a scene. An external tool makes the music data and the first
version of a scene. Studio imports the result.

Studio ships no effect. The user imports each effect as a Luau script.

## Parts

```
apps/studio  Library page, Stage pages (room, live)
     │  HTTP + WebSocket
crates/server  work folder, /api/stages, /api/library, /api/player
     │          plays the audio, drives the streams over lan
     │          src/stage/: scene model, room pixels, music data,
     │          compositing, effect host (Luau, through mlua). No I/O:
     │          the routes give it bytes and times.
```

The scene engine is the `stage` module of `crates/server`, and its API is
not stable. An effect is a Luau script in the work folder, never in the
repository. The engine holds no protocol logic. The server sends frames
through `SegmentStream` and the facade of `govee-toolkit`.

The server decodes mp3, wav, flac, ogg and m4a with `symphonia`. It carries
MPL-2.0, and its source is on crates.io.

The player sends over `lan` alone. A light of the room that does not enable
`lan` shows in the preview and receives nothing. The player reports it.

## Storage

Two places hold the files:

| Place | Holds |
| ----- | ----- |
| The configuration folder | `config.yaml`, `rooms.json`, `stages.json`, `studio.json`, `server.json` |
| The work folder | Tracks, scenes and effects: the files of the user |

The work folder is `~/Documents/Govee Studio` by default, on every platform
(the documents folder of the system). The setting `work_folder` changes
it. The server keeps it in `server.json`, beside the sharing switch. A
backup carries the `tracks`, `scenes` and `effects` folders. An import puts
them in the work folder of the server that imports, and keeps its setting. A
reset of the settings keeps it. The server creates the folder at the first write.

```
<work folder>/
  tracks/<track id>/
    track.json
    audio.<ext>           mp3, wav, flac, ogg or m4a
    music.json
    scenes/<scene id>.json
  scenes/<scene id>.json  the scenes with no track
  effects/<module id>.luau
  played.json             when the player last loaded each scene
```

An id is lowercase ASCII letters, digits and `-`, 1 to 64 characters. The
server makes the id of a track or a scene from its name, and adds `-2`,
`-3` on a clash. The id of an effect module is the `id` of its manifest,
because a layer names `<module id>/<effect id>`. An import of a module id
that exists fails, unless it asks to replace the module.

`played.json` maps `<track id>/<scene id>`, or `<scene id>` for a scene with
no track, to the time of the last load in the player, in milliseconds since
the Unix epoch. A deletion of the scene or of its track removes the key. A
backup does not carry the file.

## `stages.json`

The 3D layout of a room. One entry per room of `rooms.json`, keyed by the
room id. An entry goes when its room leaves `rooms.json`. A backup carries
`stages.json`, and a reset of the devices clears it. A room without an entry
has no layout yet. The layout does not list which lights are in the room:
`rooms.json` does. A light of the room without
a position is "to place". A position of a light that left the room stays in
the file and does not show. The order of `lights` is the order in which the
user placed the lights. It is the order of the pixels of the room.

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
of its chain, 25 cm apart, and the first joint is segment 1. A strip with
`"free": true` carries any joints: the path follows the real light, as the
user draws it line by line or as a trace from a photo gives it
([Trace from a photo](#trace-from-a-photo)). A free path can carry `along`,
the place of each joint along the light: 0 at the first LED, 1 at the last
one, one number per joint, in order. A trace from a photo gives it. A chain of
lights, such as a pack of flood lights, carries `path` too: one joint per light,
at most `geometry.spacing_m` from the next, and the first joint is the light
at the controller. It can also carry `facings`, the front of each light, one
vector per joint. A light without a front faces the middle of the room, level.
For the effects, a light with a front lights its whole beam: see
[Beams](#beams).
In the lit view of Studio, a light with a front shines ahead only. `up` and
`facing` of a lamp take any direction, square to each other.

`"outdoor": true` marks an outdoor area, such as a garden or a terrace. The
views draw the ground and no walls. The height still bounds the layout.
Without `outdoor`, the area is a room.

`floor` gives the look of the floor in the views of Studio: `flat`,
`gravel` or `grass`. Without `floor`, the floor is flat. The floor changes
no light.

The `kind` of an object gives what it stands for. Without `kind`, the
object is a plain block. The `shape` of a plain block is `cylinder` (an
upright cylinder) or `sphere` (an ellipsoid) inside its `size`. Without
`shape`, the block is a box. `wall` makes a cylinder hollow: it gives the
thickness of the wall in metres, above 0 and below half of the thinner side.
In the lit view of Studio, a hollow cylinder stops no light.

| `kind` | Object | Option |
| ------ | ------ | ------ |
| `screen` | The screen that DreamView maps (`dreamview.md`, "Room"). A stage holds one screen at most | |
| `shelf` | A shelf unit | `levels`: the shelf count, 1 to 20, 4 by default |
| `chair` | A chair | |
| `sofa` | A sofa | |
| `tree` | A tree | `leaves`: `false` for a tree without leaves, `true` by default. `foliage`: the shape of the crown, `round`, `cone`, `cylinder` or `box`, `round` by default. `leaf`: what covers the crown, `broad` leaves or `needle` for pine needles, `broad` by default. `trunk`: the trunk height under the crown in metres, 0 to the height of `size`, 35 % of that height by default |
| `camera` | A camera that gives Studio a view of the room | `facing`: the direction of the view, which can point up or down. `fov`: the vertical field of view in degrees, 10 to 150, 60 by default. `portrait`: `true` gives an upright 9:16 frame, 16:9 by default |

`facing` is the direction of the front of a screen, a shelf, a chair or a
sofa, on the floor, for example `[0, 1, 0]`. Without `facing`, the object
faces the middle of the room across its thinner side. A camera without
`facing` looks at the middle of the room, level. Studio draws a piece
of furniture as boxes inside its `size`, and the crown of a tree with leaves
as clusters of leaves or needles in the shape of `foliage`, above `trunk`. In the lit
view, these parts, not the whole `size`, stop the light.

### Pixels

The `stage` module turns a layout into pixels, one per zone that the device
streams. Each pixel has `pos` (metres), `u` (0 to 1 along the fixture), `h`
(0 to 1 up a lamp), `angle` (radians about a lamp), `ring`, `col`, `kind`,
`light` (the device id) and `seed` (its index in the room). The lights come in
the order of `lights` in the layout, and the pixels of a light in zone order.
A move of a light in the layout keeps its place in the order. A light placed
again after its removal goes last.

| `kind` | When | Pixels |
| ------ | ---- | ------ |
| `bulb` | The family is a bulb, or the device file gives no native pixel count | One |
| `lamp` | `measurements.segment_grid` is set and the light has `position` | The grid, in ring order, `segment_chain` and `zone_0_end` applied |
| `strip` | The light has `path`, and the device file gives `geometry.units` equal to its joint count | `native_pixels`, shared by the lights in zone order, each at its joint |
| `strip` | The light has `path` and `along` | `native_pixels`: pixel `i` of `n` at the place `i / (n - 1)`, on the line between the two joints that hold that place |
| `strip` | The light has `path` | `native_pixels`, spread evenly along the path |
| `point` | Any other | `native_pixels`, all at `position` |

The lamp geometry (radius 0.06 m, height 0.28 m) is an estimate, not in a
device file. The direction of the ring (counter-clockwise about `up`, from
`facing`) is an assumption. Only the look of a spatial effect on the lamp
depends on them.

### Trace from a photo

Studio derives the `path` of a strip from one photo of the lit light and the
room. The server fits the pose of the photo, and keeps no photo.

1. `POST /trace/light` paints LED `k` of `n` in the hue `300 * k / (n - 1)`
   degrees, over the `lan` stream. The light shows one hue per LED where the
   stream reaches every LED, else one hue per zone. The scale stops at 300°,
   so the two ends do not meet on the hue circle. With `every`, LED `k` is
   white when `k` is a multiple of `every`: these are the marks. The server
   sends the scale again each second, for 10 minutes at most.
2. The user takes the photo from a camera block of the room. The pose of
   the block is the first pose of the photo.
3. Studio draws the edges of the room and of its blocks on the photo. The
   user drags 4 corners or more onto their place on the photo.
   `POST /trace/solve` fits the pose to these anchors (Levenberg-Marquardt on
   the turn and the eye). From 6 anchors, the fit also finds the focal length.
   The camera block pulls the fit, so anchors on one plane do not move the
   pose far. The pull falls as `4 / n` with `n` anchors. A dashed line joins
   each anchor to the place of its corner in the fit. A corner that sits close
   to another one on the photo shows when the zoom pulls them apart.
4. The user traces the shape: the plug, then points along the light to its
   far end. A click on a line between two points adds a bend.
5. Apart from the shape, the user places the white marks, in order, with a
   click on the line of the shape. Each mark stays on the line and becomes a
   joint there.
6. Studio casts the ray of each point into the room: the first block it
   enters, else the wall, the floor or the ceiling that it leaves by. A
   camera block stops no ray.
7. The points become the free `path`. The plug gives `along` 0 and the far
   end 1. A mark gives its LED over `n - 1`. Each other joint takes its
   place from its distance between the two known places around it.

The shape holds the whole light: the LEDs between two known places fill the
line between them, whatever its length. More marks give a closer match.
When the light does not turn on, the user traces the shape alone: the LEDs
take their place from the distance along it.
A neon rope takes no marks: its LEDs sit at one pitch along the cable, so the
shape alone places them.
The wheel zooms the photo about the pointer. A drag moves the photo and adds
no point: a point comes from a click alone. The view goes past the edges of
the photo, so a corner of the room that the photo cuts off can be pinned.
The light shows a white mark every 20 LEDs. It shows the scale on the photo
step alone, and goes back on the other steps.

The focal length is a 35 mm equivalent, as a phone gives it. The server
reads no EXIF: Studio sends the size of the photo upright.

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

`scenes/<scene id>.json`. A scene targets one room. A scene in the folder of
a track plays with that track. A scene in `scenes/` of the work folder has no
track: it gives `duration`, and plays in silence for that duration.

A scene has one of two modes, and the mode is fixed at the creation:

| `mode` | The timeline holds | The lights receive |
| ------ | ------------------ | ------------------ |
| `stream` | Layers: Luau effects that paint pixels | One `SegmentStream` per light that has segments, and a color on the beat for a bulb (see [Player](#player)) |
| `cues` | Cues: a state, a scene of the device or a drawing, at a time | The native commands of the cue, and no stream |

The user never mixes the two in one scene. A light can take a stream or
commands, not both at once: a native command stops a stream. A bulb of a
`stream` scene takes colors: the `razer` channel rendered nothing on the bulb
that was probed (`devices/H6008.yaml`).

```json
{
  "version": 1,
  "name": "caliente",
  "room": "living-room",
  "offset_ms": 0,
  "master": { "gain": 1, "gamma": 1.3, "attack": 0.07, "release": 0.18 },
  "bulbs": { "lead": 0.25 },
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
| `mode` | `stream` or `cues`. A write that changes the mode of a scene that exists fails | `stream` |
| `duration` | Seconds, 1 to 86400. A scene with no track must give it. A scene of a track must not: the track gives it | |
| `offset_ms` | Moves the lights later (+) or earlier (-) against the sound | `0` |
| `favorite` | Home and the menu bar panel of Studio show the scene. A copy is not a favorite | `false` |
| `master` | `gain`, `gamma`, and the per-pixel low-pass: `attack` and `release`, time constants in seconds. `stream` only | as above |
| `bulbs` | `lead`: a bulb receives the color of the scene this many seconds early, 0 to 1. A bulb fades to a new color on its own, so the fade ends near the time of the color. The best value depends on the model. A change made while the scene plays reaches the lights this much later. `stream` only | `{ "lead": 0.25 }` |
| `palettes` | A timeline: from `from`, the palette crosses to `stops` in `fade` seconds | `["#ff2a6d", "#7b2cff", "#05d9e8"]` |
| `cycle` | Device ids that an effect walks, for example the origin of a ripple | every light of the room |
| `lights.<id>` | `gain`, `zoom` (spreads the pixels of a light about its center for the effects, 5 for a lamp), `attack`, `release`, `brightness` (1-100, 100 by default), `rate_hz` (30), `gradient` (off), `zones` (a count, or `[{ from, zones }]`). Without `zones`, a light streams every pixel. When the device file measured a clean rate under 20 Hz for that count, it streams the largest measured count that keeps 20 Hz. In `cues` mode, `lights.<id>` takes `lead` alone (see [Cue](#cue)) | |
| `rows` | The rows of the timeline, in order. A row has no effect on the render | one row per layer or cue, one row per light of the room in a `cues` scene |
| `layers` | The layers. A `cues` scene must give none | `[]` |
| `cues` | The cues. A `stream` scene must give none | `[]` |
| `lenses.<id>` | The lens of the camera block `<id>` of the room for this scene: `fov`, 10 to 150, and `portrait`. It replaces the lens of the room in the views of Studio. The aim stays the one of the room. The player does not read it | the lens of the room |

`palettes`, `cycle`, `master` and `bulbs` are for the effects: a `cues`
scene must not give them.

### Layer

| Key | Meaning | Default |
| --- | ------- | ------- |
| `id` | Unique in the scene | |
| `row` | The row id | |
| `effect` | `<module id>/<effect id>`. An empty layer paints nothing | empty |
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

A layer that names a light that is not in the room paints nothing. The
timeline shows a warning on a layer whose effect is not imported, and the
layer renders nothing.

### Cue

A cue sets some values on some lights at a time `at`. A value holds until a
later cue changes it on the same light. A cue has no end and no fade: a
fade is what the firmware does on its own.

```json
{
  "version": 1,
  "name": "evening",
  "room": "living-room",
  "mode": "cues",
  "duration": 120,
  "lights": { "1C:8B:C4:A2:C0:46:64:6E": { "lead": 0.1 } },
  "rows": [{ "id": "1C:8B:C4:A2:C0:46:64:6E", "label": "lamp" }],
  "cues": [
    { "id": "c1", "row": "1C:8B:C4:A2:C0:46:64:6E", "at": 0, "only": ["1C:8B:C4:A2:C0:46:64:6E"],
      "set": { "power": true, "brightness": 60, "color": "#ff8800" } },
    { "id": "c2", "row": "1C:8B:C4:A2:C0:46:64:6E", "at": 12.5, "only": ["1C:8B:C4:A2:C0:46:64:6E"],
      "set": { "scene": "Aurora", "hue": 30 } }
  ]
}
```

Studio writes one row per light of the room, with the device id as the row
id, and one light in the `only` of each cue. The format also takes a cue
with several lights in `only`, or with no `only`: Studio splits it into one
cue per light when it opens the scene.

| Key | Meaning | Default |
| --- | ------- | ------- |
| `id` | Unique in the scene | |
| `row` | The row id | |
| `at` | Seconds, from 0 to the duration | |
| `only` | Device ids that the cue sets | every light of the room |
| `label` | A name that the timeline shows | none |
| `set` | The values. The keys and the values are those of `POST /api/apply`, without `ids` and `music`: `power`, `brightness`, `color`, `color_temp`, `segment`, `gradient`, `scene` with `hue`, `draw` | |

`set` must give one value at least. The check refuses a value that a light
of `only` does not support, as `POST /api/apply` does. A light that is not in
the room makes the check fail.

The values fall in four groups. A cue replaces the group that it sets, on
each light of `only`, and keeps the other groups:

| Group | Keys |
| ----- | ---- |
| Power | `power` |
| Brightness | `brightness` |
| Look | `color`, `color_temp`, `segment`, `scene` with `hue`, `draw`. One of them at most in a cue |
| Gradient | `gradient` |

The state of a light at `t` is, for each group, the value of the last cue at
or before `t` that sets that group on that light. A group that no cue has
set yet keeps the value of the light before `play`.

`lights.<id>.lead` sends each cue of that light this many seconds before
`at`, 0 to 1. It covers the latency of a model, and only a measurement
gives its value.

The preview paints the state at `t`: `power` off is black, `brightness`
scales the color, `color` fills the light, `color_temp` is the RGB of the
kelvin, `segment` and `draw` paint their zones. `scene` paints the palette
of the scene, turned by `hue`, in equal parts along the light. The colors
stay still because the firmware plays the animation. The palette comes from
the cached scene library of the model ([`protocol/ble.md`](protocol/ble.md)
6.5). A scene with no palette, or a model with no cached library, paints
grey.

### Render

For each frame of a `stream` scene at time `t`, the `stage` module:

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

An effect module is a Luau script, `effects/<module id>.luau` in the work
folder. One module holds one or more effects. The server compiles the script
with `mlua` when it loads it, and runs it in a sandbox. The examples at the
end of this section are a start.

### Manifest

The script returns a table. Its keys, without the functions, are the
manifest:

```lua
local flame = {
  id = "flame",
  name = "Flame",
  kinds = { "lamp", "strip" },
  params = {
    { key = "by", type = "band", default = "bass" },
    { key = "low", type = "number", default = 0.2, min = 0, max = 1, step = 0.01 },
    { key = "on", type = "event", default = "beat" },
    { key = "color", type = "color", default = 0 },
    { key = "colors", type = "colors", default = {} },
    { key = "bars", type = "number", optional = true, min = 1 },
  },
}
-- flame.create, flame.frame and flame.pixel: see "Script".

return { id = "poc", name = "POC effects", version = "1.0.0", effects = { flame } }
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
| `text` | Any text, the empty text included |
| `json` | Any JSON value. The inspector shows a JSON field |

A parameter has a `default`, and can have `label`. A `number` and an
`integer` can have `min`, `max` and `step`. An `enum` has `options`.

`default = {}` is the empty list for `colors` and `times`: Luau has one
table type, so the host reads an empty table as an empty list for these two
types.

`optional = true` lets a parameter be unset. The unset value is `null` in a
layer and `nil` in the script. Without `default`, an optional parameter is
unset by default. The inspector shows the unset value as "None": the first
choice of a list, or an empty number field. A parameter that is not optional
must have a value.

The inspector of Stage builds its controls from the manifest. The host
refuses a parameter that the manifest does not declare, or a value outside its
range, and the layer renders nothing. The script reads the raw value of a
parameter: it gives an `event` value to `events`, and a `light` value to
`origin`.

### Script

Each effect table has these functions. Only `pixel` is required.

| Function | Called | Answer |
| -------- | ------ | ------ |
| `create(params, ctx, pixels)` | Once per layer | The state of the layer, any value. Without `create`, the state is `params` |
| `frame(state, f, ctx)` | Once per frame, before the pixels | The alpha, 0 to 1. It multiplies the opacity of the layer, and 0 or less skips the frame. Without `frame`, or with `nil`, the alpha is 1 |
| `pixel(state, px, f, ctx)` | Once per pixel and per frame | A color `{ r, g, b }` or 3 numbers, linear RGB 0 to 1, or `nil` to leave the pixel |

`params` holds every parameter of the manifest that has a value. The host
checked each value and filled each default. An unset optional parameter is
`nil`. `error(text, 0)` in `create` refuses the creation,
and the player shows `text`.

`ctx` holds `bounds` (`lo`, `hi`, `center`, before `zoom`), `lights` (`id`,
`kind`, `center`, `pixels`, in room order), `cycle`, `layer` (`from`, `to`,
the end of the track when the layer gives none), and `music` (`duration`,
`tempo`, `period`, `key`, `sections`). A list starts at index 1.

`pixels` is the list of the pixels that the layer paints, in room order. A
pixel `px` holds:

| Key | Value |
| --- | ----- |
| `x`, `y`, `z` | The position in metres, after `zoom` |
| `u` | 0 to 1 along the fixture |
| `h` | 0 to 1 up a lamp, 0.5 for other kinds |
| `angle` | Radians about a lamp, from `facing` |
| `ring`, `col` | The ring of a lamp, 0 at the bottom, and its column, or the index along a strip |
| `kind` | `bulb`, `lamp`, `strip` or `point` |
| `light` | The index of its light in `ctx.lights` |
| `seed` | The index of the pixel in the room, from 0 |
| `level` | `true` outdoors on a light whose beam runs within 30 degrees of level: the beam lights no surface (see [Beams](#beams)) |

A pixel is read only.

#### Beams

A light of a chain with `facings`, such as a flood light, shines along a
beam. The beam starts at the light and ends on the first wall, floor or
ceiling that it meets. Outdoors, only the ground stops it. A beam that meets
nothing ends 4 m from the light. Outdoors, a beam within 30 degrees of level
lights no surface: the effect receives the light pixel alone, with `level`
set, and a spatial effect can leave it black. The effect receives one pixel each 25 cm
along the beam, 24 at most, each with the place on the beam and the other
keys of the light pixel. The brightest of them gives the color of the light.
`ctx.lights` counts these pixels. `GET /api/stages/{room}/pixels` lists the
light pixel alone.

The frame state `f` holds:

| Key | Value |
| --- | ----- |
| `t`, `dt` | The time of the music and the time since the previous frame, in seconds. `dt` is 0.001 to 0.25 |
| `period`, `tempo` | Seconds per beat, and beats per minute |
| `bands` | The bands at `t`, 0 to 1, by name: `sub`, `bass`, `lowmid`, `mid`, `high`, `rms`, `centroid`, `voice` |
| `beat`, `bar` | The grids at `t`: `index` (-1 before the first mark), `phase` 0 to 1, `total`. With no mark at all, the beat grid runs at `period`, the bar grid at 4 periods, and `index` stays -1 |
| `chroma` | The chroma of the current beat, 12 values 0 to 1, C first |
| `spectrum` | The spectrum at `t`, 0 to 1 per band |

### Globals

| Global | Answer |
| ------ | ------ |
| `palette(x)` | The color of the palette of the layer at `x`. The palette repeats each unit, and fades from the previous palette |
| `events(on, t0, t1)` | The events of an `event` value in `(t0, t1]`: `{ t, strength, index }`, by time. For a kind, `index` is the place in the kind. For `[[t, strength], ...]`, the strength is 1 when missing, and `index` is the place in the list. For `{ words, add }`, each word that matches `words` (as `words()`) and each `[t0, end]` of `add` gives one event at its start, with a strength of 1. An empty `words` matches no word. The host builds this list once per value and per layer |
| `thinner(gap)` | A function `keep(e)` that answers `true` for an event (or a time) at least `gap` seconds after the last event that it kept, and `false` for the others. `gap` is seconds (a number, or a text such as `0.3`), `beat` (0.9 period), `bar` (3.6 period), or `nil` or the empty text (keep all). Make one per layer, in `create` |
| `origin(light, n)` | The point of a `light` value: `{ x, y, z }`, in metres, before `zoom`. A device id gives the center of the light, `center` the center of the room, `[x, y, z]` itself. `cycle` and `nil` give entry `n % #ctx.cycle + 1` of `cycle`: `n` counts from 0, as the `index` of an event. An unknown device id gives the center of the room |
| `notes(stem, t0, t1)` | The notes of `stem` that sound at some time in `[t0, t1]`: `{ t0, t1, midi, amplitude }` |
| `words(pattern, t0, t1)` | The words that sound at some time in `[t0, t1]` and match `pattern`: `{ t0, t1, sung, p, index }`. `sung` is the end of the sung word. `pattern` holds `\|`-separated words, each matched whole and without case. An empty pattern matches every word |
| `hex(text)` | The color of `#rrggbb`, or `nil` |
| `hsv(h, s, v)` | A color. `h` is 0 to 1 |
| `mix(a, b, k)` | `a` at `k` 0, `b` at `k` 1 |
| `scale(c, k)` | `c` times `k` |
| `pitch_hue(pc)` | The hue of a pitch class, 0 (C) to 11 |
| `to_linear(c)` | A channel of sRGB 0 to 1, in linear RGB |

The script also has the libraries `math`, `string`, `table`, `utf8`, `bit32`,
`buffer` and `vector` of Luau. It has no `io`, no `os`, no `require` and no
`print`: an effect reaches no file, no clock and no network.

### Budgets

Each layer runs in its own virtual machine, with 64 MiB of memory at most.
The run of the script and one `create` get 1 s. One frame of one layer,
`frame` and every `pixel`, gets 20 ms. An error, a wrong answer, or a
`create` that runs out of time stops the layer for the rest of the playback,
and the player reports it. A frame that runs out of time paints nothing.
The layer stops when this occurs on 5 of its last 10 frames. The limit is
wall time, so a computer under load can stop a frame that is fast. Keep a
frame well under the limit. A seek backward creates the other effects again.

### Examples

The palette along each fixture, as bright as a band:

```lua
local glow = {
  id = "glow",
  name = "Glow",
  kinds = { "strip", "lamp" },
  params = {
    { key = "by", type = "band", default = "bass" },
    { key = "floor", type = "number", default = 0.1, min = 0, max = 1, step = 0.01 },
  },
}

function glow.pixel(p, px, f)
  return scale(palette(px.u), p.floor + f.bands[p.by])
end

return { id = "demo", name = "Demo effects", version = "1.0.0", effects = { glow } }
```

A sphere that grows from a light on each event, at most one each `gap`:

```lua
local ripple = {
  id = "ripple",
  name = "Ripple",
  params = {
    { key = "on", type = "event", default = "kick" },
    { key = "gap", type = "text", default = "beat" },
    { key = "from", type = "light", default = "cycle" },
    { key = "speed", type = "number", default = 3, min = 0.5, max = 10 },
    { key = "life", type = "number", default = 1.2, min = 0.2, max = 4 },
  },
}

function ripple.create(p)
  return { p = p, keep = thinner(p.gap), live = {}, n = 0 }
end

function ripple.frame(s, f)
  for _, e in events(s.p.on, f.t - f.dt, f.t) do
    if s.keep(e) then
      table.insert(s.live, { t = e.t, k = e.strength, o = origin(s.p.from, s.n) })
      s.n += 1
    end
  end
  local live = {}
  for _, r in s.live do
    if f.t - r.t < s.p.life then
      table.insert(live, r)
    end
  end
  s.live = live
  return 1
end

function ripple.pixel(s, px, f)
  local k = 0
  for _, r in s.live do
    local age = f.t - r.t
    local d = math.sqrt((px.x - r.o.x) ^ 2 + (px.y - r.o.y) ^ 2 + (px.z - r.o.z) ^ 2)
    local wave = math.exp(-((d - age * s.p.speed) / 0.3) ^ 2)
    k = math.max(k, r.k * (1 - age / s.p.life) * wave)
  end
  if k < 0.004 then
    return nil
  end
  return scale(palette(0), k)
end

return { id = "ripples", name = "Ripples", version = "1.0.0", effects = { ripple } }
```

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
| `POST /trace/light`, `DELETE /trace/light` | `{ "device", "every"? }`: shows the hue scale on the light, with a white LED each `every` LEDs, and answers `{ "zones", "leds", "every" }`. `DELETE` puts the light back as it was |
| `GET /trace/scale?device=` | Answers `{ "zones", "leds" }` from the catalog: the hue count that `POST /trace/light` tries first. For a photo taken earlier, when the light does not answer |
| `POST /trace/solve` | `{ "size", "focal_35mm", "camera": { "eye", "forward" }, "anchors"?: [{ "room", "px" }] }`. Answers `{ "camera", "error_px", "focal_35mm" }`: the pose of the photo |
| `GET /library` | Tracks (with their scenes), `scenes` (the scenes with no track, with their `duration`) and effect modules (with their manifests) |
| `POST /library/tracks` | Multipart: `audio` (mp3, wav, flac, ogg or m4a), optional `music` (`music.json`, which a scene needs), optional `title` (the name of the audio file by default) and `scene` files |
| `GET /library/tracks/{track}/audio` | The audio file, with range requests |
| `GET /library/tracks/{track}/music` | `music.json` |
| `DELETE /library/tracks/{track}` | Moves the folder to the trash of the system |
| `GET /library/tracks/{track}/scenes/{scene}` | The scene |
| `PUT /library/tracks/{track}/scenes/{scene}` | Writes a scene that exists, after a check. When the player holds that scene, it renders the new one from now |
| `POST /library/tracks/{track}/scenes` | Creates a scene from a scene or `{ "name", "room", "mode" }`, or copies one with `{ "from": "<scene id>" }`. `mode` is `stream` by default |
| `DELETE /library/tracks/{track}/scenes/{scene}` | Moves the scene to the trash |
| `GET`, `PUT`, `DELETE /library/scenes/{scene}`, `POST /library/scenes` | The same, for a scene with no track. A new scene gives `{ "name", "room", "duration", "mode" }` |
| `POST /library/effects` | Body: the text of the `.luau` script. Checks the manifest. `?replace=true` replaces a module with the same id |
| `GET /library/effects/{module}` | The `.luau` script, to export it |
| `DELETE /library/effects/{module}` | Moves the module to the trash |
| `GET /player` | The state of the player |
| `POST /player/load` | `{ track, scene }`: loads, opens nothing yet. Without `scene`, the track plays alone: audio only, no light. Without `track`, `scene` is a scene with no track. With `mix: true`, a scene with no track and a track alone play together: the track goes on under the scene |
| `POST /player/lift` | Stops the scene and keeps the track under it |
| `POST /player/play`, `POST /player/pause`, `POST /player/stop` | Starts, holds (the held frame goes again each 20 s, so that the streams stay armed), or stops and closes the streams |
| `POST /player/seek` | `{ t }`, from 0 to the duration. The engine renders the 1.5 s before `t` first, so that the low-pass reaches the colors of the scene |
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
`track` is `null` for a scene with no track.

## Player

One player per server. The clock is the position of the audio output, so the
lights follow the sound and not the reverse. The player subtracts the output
delay that the system reports, so the clock is the sound that plays now. A
Bluetooth output adds about 200 ms.

1. `load`: reads the track, the music data and the scene, builds the pixels of
   the room, and creates the effects.
2. `play` with the lights on: reads the state of each light, powers it, sets
   its brightness (100 when the scene gives none), and
   opens one `SegmentStream` per light that has segments, at the zone count
   and the rate of the scene (the clean rate of the device file when it is
   lower). Holds the lead-in, then starts the audio. With `blackout` (the
   editor of the scene asks for it), the lights show black for the lead-in.
   Without it, they show the first frame of the scene: a light that is on
   gets no power command, and the brightness goes after the first frame
   (with the first color for a bulb), so that the previous look of the
   light does not light up. With a transition in the settings of the
   server (`transition_ms`), the scene comes in from the look of each light
   over that time: its solid color or white, the drawing or the paint of
   zones that the server sent last, or the palette of a scene of the device
   in equal parts along the light. A light that is off starts from black. A
   music effect starts from the color of the light. The brightness ramps
   from its value before the scene to the one of the scene over the same
   time.
3. Each tick renders the frame `bulbs.lead` seconds after the audio
   position minus `offset_ms`. A positive offset moves the lights later. A
   stream receives the frame of the audio position, kept until then. A bulb
   receives the newest frame, so that its own fade ends near its time. A
   bulb receives a color before each beat, at most one each 0.45 s. With no
   beat, or after the last beat of the music, it receives a color when its
   color changes, at most one each 0.45 s, and its color again each 2 s.
4. `stop`: holds black with `blackout`, closes the streams, and puts each
   light back in the state that it had before `play`. A light that streams
   gets back its brightness and its power, and the close of the stream gives
   back its color. Without `blackout` and with a transition, each light
   first goes from the last frame back to its look before the scene over
   that time. A change of the light, or another scene, stops that
   transition.

A scene with no track plays on the system clock for its `duration`, with no
audio. Its music has no beat, no event, no note and no word, and every band
reads 0. The beat and bar grids run at a nominal 120 BPM, and their `index`
stays -1. The player sends a bulb its color at most once each 0.45 s, as for
a track with no beat.

A light that fails to open its stream shows as a fault, and the other lights
go ahead. A stream that fails during the playback stops for that light only.

### A `cues` scene

The clock and the commands of the player are the same. The lights receive
commands over `lan` alone, as the streams do, and the player opens no
stream.

1. `load`: reads the track and the scene, and builds the pixels of the room
   for the preview. It creates no effect.
2. `play` with the lights on: reads the state of each light, then applies the
   state at `t` (see [Cue](#cue)) to each light, holds the lead-in of 1 s,
   then starts the audio.
3. Each tick sends each cue whose `at` minus the `lead` of its light the
   clock has passed since the last tick, in the order of `at`. A cue sends
   one command per light, through `POST /api/apply` logic. The preview
   paints the state at `t`.
4. `seek`, and `PUT /player/scene` while it plays: applies the state at the
   new `t` to each light, with no replay of the cues before it.
5. `pause` sends nothing more. `stop` puts each light back in the state that
   it had before `play`. A light that showed a drawing or a scene of the
   device gets a native color command, because the device keeps playing what
   it stored: the color that it reported before `play`, or white when it
   reported none.

Every light of the room in `rooms.json` receives its cues, with or without a
position in the layout. The preview paints the placed lights only. A
command that fails shows as a fault for that light, and the other lights go
ahead.

Studio, the Library and the Stage page, and the mobile view, send the same
commands. The audio plays on the computer that runs the server.

## Studio

### Library

Segments: All, Presets, Scenes, Tracks, Effects. Scenes are the basic
scenes that Home saves: the scenes of Stage show in Stage alone. A track
shows its title and duration. Import takes an audio file, with its
`music.json` for the scenes of Stage, or a folder that holds them and a
scene. An effect module shows its effects, and has Export and Delete. The
player bar at the bottom of the shell shows the scene that plays, the time,
and Play, Pause and Stop.

### Stage

`/stage` lists the stages, the scenes and the effect modules. Its + button
imports files, or creates a scene for a room, with a track or with no
music for a duration. The dialog asks for the mode: commands and scenes
(`cues`) or real-time effects (`stream`). A scene card shows its mode. The
menu of a scene card renames, duplicates or deletes the scene. The menu of a room
card renames the room. Each room has two pages:

- **`/stage/<room>`**: the 3D editor. An isometric view of the room, blocks
  for the furniture (a plain block, a TV, a shelf, a chair, a sofa, a tree
  or a camera, picked in the side panel before the block is drawn), the
  place tool, the joints of a strip, the turn of a lamp. The lights of the
  room that have no position are in a list "to place". The view picker
  also shows the room in perspective from the front, the right, the back
  or the left, and from each camera. A side view edits the room as the
  view from above does, but a drag keeps the depth of the block. A camera
  view does not edit the room. The group tool (G) takes several blocks and
  lights, by a click on each or by a frame, and a drag moves them
  together. The front view looks from +x toward -x,
  and the right view looks from +y. The
  tools, undo and redo are in the title row. The Save button
  writes the layout. A change stays on the page until a save, and the page
  asks before it goes with changes that are not saved.
- **`/stage-live/<room>?track=<track>&scene=<scene>`**: the live editor of
  one scene. The title gives the names of the scene and of the room. The
  page shows the floor with the preview frames, the inspector of the
  selected layer, and the timeline. A change of the frame or of the lens of
  a camera view goes into `lenses` of the file at once, without the other
  changes of the page, and Undo does not take it back. A drag that turns
  the camera stays on the page. The timeline shows a ruler, the level
  of the audio with a mark at the start of each section of the music (the
  label shows on hover), and one row per `rows` entry. A scene with no
  track shows no sections and no audio, and the inspector gives its
  duration. A layer is a clip: drag it, drag its edges, delete it. Clips
  that overlap on a row show on levels. The edge between two clips that
  touch moves both clips. A click on the empty part of a row adds a clip
  with no effect and selects it.
  Each edit goes to `PUT /player/scene` at once. Undo, redo and the Save
  button are in the title row. Only Save writes the file, and the page
  asks before it goes with changes that are not saved. When the page goes,
  or the tab closes, the scene stops.

  In a `cues` scene, the rows are the lights of the room, and a row holds
  cues in place of clips. A row cannot be added, renamed or moved. A cue
  shows as a block from its `at` to the next cue of the row, with a swatch
  of its look. Two cues of a row stay 0.1 s apart at least: drag moves a cue
  between its neighbors, and an add on a time that a cue holds does nothing.
  When the file gives two cues of a light at one time, Studio keeps the last
  one. A click on the empty part of a row adds a cue at that time and
  selects it. Copy and paste moves a cue to another light, and the paste
  drops the values that the light does not support. The inspector of a cue
  gives `at`, the light, and the controls of Home for the values of `set`:
  power, brightness, color, white, segments, gradient, the scenes of the
  device with their hue turn, and the drawing. A control shows only when the
  light supports it.

Stage needs a desktop screen. A phone can play a scene.
