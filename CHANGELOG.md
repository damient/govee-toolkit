# Changelog

This file records the device catalog in [`devices/`](devices/). Every package
reads that catalog. Each package records what its own code does in
its own file. The repository's
[releases page](https://github.com/damient/govee-toolkit/releases) shows what
each package published. A tag there carries the changelog section that it
shipped.

| Package | Changelog | Version |
| ------- | --------- | ------- |
| `govee-toolkit` (Rust) | [`packages/rust/CHANGELOG.md`](packages/rust/CHANGELOG.md) | 1.25.0 |
| `govee-toolkit-cli` (Rust) | [`packages/rust/crates/cli/CHANGELOG.md`](packages/rust/crates/cli/CHANGELOG.md) | 1.16.0 |
| `govee-toolkit-dmx` (Rust) | [`packages/rust/crates/dmx/CHANGELOG.md`](packages/rust/crates/dmx/CHANGELOG.md) | 1.7.0 |
| `govee-toolkit-server` (Rust) | [`packages/rust/crates/server/CHANGELOG.md`](packages/rust/crates/server/CHANGELOG.md) | 0.8.1 |
| `govee-toolkit` (Python) | [`packages/python/CHANGELOG.md`](packages/python/CHANGELOG.md) | 1.13.0 |
| `govee-toolkit` (Node) | [`packages/node/CHANGELOG.md`](packages/node/CHANGELOG.md) | 1.12.0 |
| Studio (web UI) | [`apps/studio/CHANGELOG.md`](apps/studio/CHANGELOG.md) | 26.12.1 |
| Studio desktop app | [`apps/desktop/CHANGELOG.md`](apps/desktop/CHANGELOG.md) | 26.12.1 |
| `govee-toolkit-mcp` (MCP server) | [`integrations/mcp/CHANGELOG.md`](integrations/mcp/CHANGELOG.md) | 0.5.1 |
| Stream Deck plugin | [`integrations/streamdeck/CHANGELOG.md`](integrations/streamdeck/CHANGELOG.md) | Unreleased |

## Catalog

The catalog version is the first date below. A package embeds the catalog
at build time, and a `catalog-YYYY-MM-DD` tag publishes it as a signed
bundle that `govee catalog update` installs
([`docs/catalog-updates.md`](docs/catalog-updates.md)). `catalog.json` is the
generated artifact, and it carries the schema revision that it was built at.

### 2026-12-27

#### Changed

- `H6022`: `command_gap_ms` over `lan` is 100, not 50. After a rest, the lamp
  lost the color sent behind a power and a brightness more often at 50 ms.

### 2026-12-26

#### Added

- `H8022`, Table Lamp 2(S), takes the commands of `H6022`, from the
  configuration of the phone controller. Not tested on a unit.
- `H6056`, `H61F2`, `H7057`, `H7058` and `H8057` take the Wi-Fi setup over
  `ble` and the read of the Wi-Fi MAC, from the layout. Not tested on a unit.

#### Changed

- `ble-wifi-provision` family: `wifi_joined` reads the join report, seen on
  `H6008` and `H6022`. `join_wifi()` waits for it on each model, 60 s at most.
- `H6022`: `colortemp` over `ble` takes the white triplet of the `ble-white`
  family, 0 by default. The lamp ignores it.

### 2026-12-20

#### Added

- `H7057`, 4 flood lights, tested on a unit over `lan`, `ble` and `cloud`:
  power, brightness, color, 2700 to 6500 K, 4 zones, music, scenes on `lan`.
- `H8057`, the US version of `H7057`, and `H7058`, a pack of 6, take the
  commands of `H7057`. Not tested on a unit.
- `families/lan-zone-brightness.yaml`: zone brightness over `lan` in `ptReal`,
  tested on `H7057`, `H6022` and `H61A0`. Files with zone brightness take it.
- `geometry` takes `units` and `spacing_m`: lights on one cable, at most
  `spacing_m` apart. `H7057` declares 4 lights, 3 m apart at most.
- 72 listed strips and ropes get the `length_m` that their model name gives,
  as `(5m)`. A kit as `(2*10m)` gets the sum.
- `H619A` to `H619E`, `H619Z`, `H61C2`, `H61C3` and `H61F2` get the
  `geometry.length_m` that their model name gives.
- `H70C4`, a 20 m string of 200 LEDs, tested over every mode: 2700 to 9000 K,
  10 zones, music, scenes on `lan`, and each LED through the segment channel.
- `H80C4`, `H70C5`, `H80C5`, `H70C7` and `H70C9` take the commands of
  `H70C4`, with their LED count, zones and length. Not tested on a unit.
- `frame_gap_ms` in `measurements:`: `H70C4` records 50 ms over `lan` and
  10 ms over `ble`, and its five siblings take the same values.
- `listed/govee-lan-white-2700-9000.yaml` takes the 12 listed models with
  that range.
- 142 listed models get `colortemp`, which the phone controller offers in
  their color tab, over the newest range that it gives each model.
- `H6061`, `H6066`, `H6067`, `H619A` to `H619E` and `H619Z` get `colortemp`
  from 2000 to 9000 K, from the same source. Not tested on a unit.

#### Changed

- `H7057`, `H8057` and `H7060` are named as packs of 4, and `H7058` as a pack
  of 6. `H7063` is the Outdoor Triad Flood Light.
- `listed/govee-lan.yaml`, `listed/govee-lan-white-1000-10000.yaml` and
  the three flood light files require `govee-toolkit` 1.24. An earlier build
  keeps its own.
- `H6022` and `H61A0` over `lan` go from `capped` to `full`: they reach zone
  brightness there.
- `listed/govee-lan-white-2000-6500.yaml` requires `govee-toolkit` 1.23.
  `-2000-9000`, `-2200-6500`, `-2700-6500` and `-2700-9000` require 1.24. An
  earlier build keeps its own.

### 2026-12-15

#### Added

- Govee's LAN list adds `H612A` to `H612F`, `H61E5`, `H61E6`, `H6250`, `H805D`,
  `R1630`, `R1771`, `R3352`, `R6871` and `R8067` to `govee-lan.yaml`.
- `listed/govee-lan-white-<min>-<max>.yaml` gives `colortemp` to 101 listed
  models, over the newest range that the phone controller gives each one.
- `listed/govee-lan-dimmable-white-2700-6500.yaml` gives `colortemp` to
  `H60B0`, `H60B3`, `H8015` and `R60B3`, which leave `govee-lan-dimmable.yaml`.
- `listed/draw.yaml` gives 69 listed models the drawing of the phone
  controller: 67 strips (`cells-strip`), `H8022` and `H3751` (`cells-grid`).
- No listed white range and no listed drawing is tested on a unit. The values
  come from the per-model configuration of the phone controller.

#### Changed

- `listed/draw.yaml` requires `govee-toolkit` 1.23. An earlier build keeps
  its own catalog for it.

### 2026-12-13

#### Added

- `measurements.disarm_settle_ms`: the delay after the disarming frame before
  a command reaches the unit. A file without it gets a default above zero.
- `H6022`: `disarm_settle_ms: 400`, measured over `lan`.
- `H61F2`, Strip Light 2 Pro (2m): the segment channel over `lan`, up to 20
  zones, measured on one unit. A frame of 21 zones or more leaves the strip
  dark. The masked zone color over 10 zones, music effects 3 to 6 and the
  strip drawing over 20 LEDs, in `ptReal`, from the frames that the phone
  controller sends to this model. These three are not tested on a unit.
- `H6056`, Light Bars RGBICWW: the segment channel over `lan`, up to 12
  zones, 6 per bar, measured on one unit. The masked zone color over 12
  zones, in `ptReal`, from the frame that the phone controller sends to this
  model. It is not tested on a unit.
- 18 models that the desktop controller lists for its screen sync: `H6046`,
  `H6047`, `H6061`, `H6062`, `H6065`, `H6066`, `H6067`, `H6072`, `H619A`,
  `H619B`, `H619C`, `H619D`, `H619E`, `H619Z`, `H61C2`, `H61C3`, `H61E0` and
  `H61E1`. Each file gives power, brightness and color over `lan` and
  `cloud`, and the segment channel over `lan`, with the segment count and
  the `gradient` value that the desktop controller sends. They are not
  tested on a unit.
- `measurements.reactive_zones`: the zone count at which a unit follows a
  live source with no visible lag. `H6022` records 12.

#### Changed

- `segment_color` of `H6056`, `H61A0`, `H61A1`, `H61A2`, `H61A3` and `H61A5`
  takes a `gradient` default: the value that the desktop controller sends,
  0 for `H6056` and 1 for the others.

- The listing names the length of each model of the Strip Light 2 Pro
  (`H61F2`, `H61F5`, `H61F6`), the COB Strip Light 2 (`H1AB1`, `H1AB2`,
  `H1AB3`) and the COB Strip Light 2 Pro (`H1AA2`, `H1AA5`).
- The listing names the size and the shape of each Ceiling Light Pro:
  `H60A6` 38 cm round, `H1232` 38 cm square, `H1252` 46 cm square and
  `R1250` 46 cm round.
- A name that starts with `RGBIC`, `RGBICW`, `RGBICWW` or `RGBWIC` puts the
  type first and the color format after it: "RGBIC LED Neon Rope Lights (3m)"
  becomes "LED Neon Rope Lights RGBIC (3m)". This covers the listing and the
  device files of `H61A0`, `H61A1`, `H61A2`, `H61A3` and `H61A5`.

### 2026-12-08

#### Added

- `H14B1`: power, brightness, color and white over `lan`, `ble` and `cloud`,
  plus scenes, Wi-Fi setup and the host colour channel over `ble`.
- `ble-white` and `ble-host-color` families: the `ble` white entry and the
  host colour channel, which `H6008` and `H14B1` include.
- `H6008`: on ble 1.01.25, one host colour frame shows as a flash, and a
  stream of about 17 frames a second holds the colour. Recorded by eye.
- `H61A1`, `H61A3`, `H61A2` and `H61A5`: the 2 m, 4 m, 5 m and 10 m
  lengths of the `H61A0` rope, with its command table over `lan`, `ble` and
  `cloud`. Nobody tested them: every mode stays `unknown`. The LED counts
  (28, 56, 70 and 140) come from the per-model configuration of the phone
  controller.
- `ble-zone-mask` and `cloud-zone-settings` families: the `H61A0` entries
  that the four lengths share, with the same bytes.
- `H6004`, `H6006`, `H6009`, `H600A` and `H6010`: bulbs that the phone
  controller gives the device type and components of `H6008`, with its
  command table. Nobody tested them: every mode stays `unknown`.
- `R14B1`, `H1401` and `H14A1`: bulbs with the mode tabs and the colour
  frame of `H14B1`, and its command table. Nobody tested them.

#### Changed

- A device file with an empty `verified.by` needs no conformance vector.
  Each of its commands must have the layout of a command that a tested file
  declares under the same name.
- A file that includes a family declares at least the `requires:` of that
  family. `cargo test` checks it.
- `H61A0`: the four lengths leave `candidate_aliases`, since each has its
  own device file. `H6008` drops its `candidate_aliases` for the same reason.
- `H8015` takes the name `LED Bulb` in `govee-lan-dimmable`, the name that
  the phone controller gives it.

#### Removed

- **Breaking:** `H6008`: `scene_rgbic` over `ble`, since the library of the
  model holds no type 2 scene. Send `scene_rgb` or `scene_builtin`.

#### Fixed

- `H61A0`: `segments.count` and `segment_count_app` are 15, as painted and
  counted on the unit. The four lengths take the same count.

### 2026-12-07

#### Changed

- **Breaking:** `scene-rgbic` splits `scene` into `scene_rgb` (type 1) and
  `scene_rgbic` (type 2) on `H6008`, `H61A0` and `H6022`. Send one of them.
- `devices/schema.yaml`: `measurements.command_gap_ms`, per mode, the
  shortest gap between two commands that loses none.
- `H6008`: `scene_rgbic` exercised over `ble` with a type 2 scene of the
  `H61A0` library, since its own library has none.
- `H6022`: `command_gap_ms: { lan: 50 }`, measured on the unit.

### 2026-12-06

#### Changed

- `H61A0` and `devices/listed/govee-lan.yaml`: a name ends with its length,
  size, LED count or pack count, as "RGBIC LED Neon Rope Lights (3m)".
- `devices/listed/govee-lan.yaml`: a size in inches is now in centimeters,
  rounded, as "Ceiling Light (30cm)".
- `devices/listed/govee-lan.yaml`: H70B1, H70B6 and H70BC move to the
  category "Curtain Lights", and H6076 drops the SKU from its name.

### 2026-12-05

#### Added

- `scene-drawing` family, which `H6022` includes, and `scene-rgbic`: a scene
  takes `hue`, `role: scene_hue`, to turn its colors. NOT verified on a unit.
- `devices/music/`: 152 music effects and their controls, named in five
  languages, and 40 effect lists for 123 models. NOT verified on a unit.
- `devices/music/tables.yaml`: an entry can give the `frame:` or `transfer:`
  of an effect (`h6102-1`). Effects 50 and 51 rendered over `ble` on `H61A0`.
- `devices/music/tables.yaml`: table `h6022-1`, the 8 effects of `H6022`
  with their transfer, from the phone controller. NOT verified on a unit.
- `music-transfer` family: `music_effect` (`role: music_transfer`) over `ble`
  and `lan` (`ptReal`), in `H61A0` and `H6022`. NOT verified on `lan`.
- `H6022`: `music_effect` is NOT verified on the unit.

### 2026-12-04

#### Added

- `H6022`: `scene_drawing` plays the type 5 scenes of the library, a stored
  drawing, over `lan` and `ble`. Exercised by eye over `lan`.
- `H6022`, `H6008` and `H61A0`: `verified:` records the `ble` Wi-Fi reads,
  the join report, and LAN Control frames that got no answer. From captures.
- `devices/schema.yaml`: the roles `wifi_mac`, `wifi_joined`, `lan_control`,
  `lan_control_state`, `mac` and `join_status`, and a listing `category`.
- `ble-wifi-mac` family: `read_wifi_mac` reads the Wi-Fi MAC (`aa 14`).
  `H6008` and `H6022` include it, and both units answered.
- `H61A0`: `read_wifi_mac` takes `role: wifi_mac`.
- `devices/listed/govee-lan.yaml` and `govee-lan-dimmable.yaml`: `ble` is
  `unknown`, with `ble-wifi-mac` and `ble-wifi-provision`, from the layout.
- `H6022`: `verified:` records that `color` over `lan` ends a scene, and
  that a `color` right behind `colortemp` was dropped.
- `H61A0`: `color` over `ble` sends `33 05 15 01` with every segment in the
  mask. The vector comes from the layout.
- `devices/schema.yaml`: a `role: wifi_joined` entry can declare a `reply:`
  with no `frame:`, for a report that the device sends unasked.
- `H6022`: `wifi_joined` reads `EE 11 <status>`, which the unit sent unasked
  after a transfer, then dropped the link.

### 2026-11-30

#### Added

- `devices/listed/govee-lan.yaml` takes `H1312` and `R1312`, two ceiling
  fans with lights that Govee's LAN list adds.
- A listed model carries the `category` that its source gives, and
  `catalog.json` carries it too.

### 2026-11-28

#### Added

- `devices/schema.yaml`: the SDK reads `measurements.segment_grid`, the
  `[columns, rows]` of the `role: draw` cells, when its product is the count.

### 2026-11-25

#### Added

- `devices/schema.yaml`: `${name:16le}` writes two bytes, low byte first. The
  roles `scene` and `scene_builtin` mark the scene entries.
- `scene-rgbic` family: `scene` uploads a scene of type 1 or 2, and
  `scene_builtin` names a stored scene. Over `ble`, and `lan` in `ptReal`.
- `H61A0`, `H6022` and `H6008` (`ble` only, it ignores `ptReal`) include it.
  Scenes rendered on each, by eye. Vectors from the layout.
- `lan-music` family: `music` sends the `ble` music frame over `lan` in
  `ptReal`. See `docs/protocol/lan.md` 2.4.
- `H6022` and `H61A0` include `lan-music`: effect 4 played, by eye. `H61A0`
  effect 0 renders nothing, over `lan` and `ble`. Vectors from the layout.
- `devices/schema.yaml`: the role `draw` marks a stored drawing, and an
  `int` argument takes a `default:`, which an override can set.
- `lan-segments` family: `gradient` (`role: segment_gradient`) over `lan` in
  `ptReal`. It rendered on `H61A0` by eye. The `H6022` diffuser hides it.
- `cells-grid` and `cells-strip`: `draw_cells` takes `role: draw`, and its
  defaults hold the drawing still on black. `H61A0` vectors from the layout.

#### Removed

- `H6114`: the device file and its `ble` conformance vectors. The model is a
  car strip with Bluetooth only, out of the scope of this project.

### 2026-11-24

#### Added

- `devices/schema.yaml`: the `${frames}` payload placeholder carries every
  frame of a `frame:` or a chunked `body:` as a base64 list.
- `lan-segments` family: `segment_color_masked` over `lan` (`ptReal`). `H61A0`
  and `H6022` render 15 zones, by eye. Vectors from the layout.
- `devices/schema.yaml`: `<span:...>` and `</span>` write a length field, and
  `${cells,colors:groups}` writes cells grouped by color.
- `cells-grid` and `cells-strip` families: `draw_cells` stores a drawing on the
  device, over `ble` and over `lan` in `ptReal`. Layouts from captures.
- `H6022` includes `cells-grid` (132 cells), and `H61A0` includes `cells-strip`
  (42 LEDs). Both rendered over `lan`, by eye.

### 2026-11-20

#### Fixed

- `H6022`: `frame_rate` over `lan` gives one row per zone count, 3 Hz at 132
  zones in place of 100 Hz.
- `H6022` notes that `gradient` 1 adds small flashes to a fast rotation at 33
  zones over `lan`.

### 2026-11-19

#### Added

- `measurements.status_settle_ms`: per mode, how long a unit reports its
  previous state after a command. `H6022`, `H61A0` and `H6008` record it.

### 2026-11-15

#### Added

- `devices/listed/govee-lan.yaml` gives 261 models of Govee's LAN list with
  no device file power, brightness and color, over `lan` and `cloud`.
- `devices/listed/govee-lan-dimmable.yaml` gives power and brightness to the
  20 models of the list with no solid color.
- The listed models come from the documented layout, with every mode
  `unknown`. See [`devices/README.md`](devices/README.md).
- `dist/catalog.json` carries `listings`: the shared definition and the
  models that resolve to it.

#### Changed

- A `candidate_aliases` entry on Govee's LAN list resolves to the listing,
  never to the file that names it.

### 2026-09-27

#### Added

- `dist/api.json` lists the parameters of every method on every surface.
  `xtask api` fails when two surfaces give one parameter two defaults.

### 2026-09-26

#### Added

- `cargo run -p xtask -- api` writes `dist/api.json`, which joins each role
  to its method on every surface. `api --check` fails on a missing method.

### 2026-09-25

#### Added

- `devices/schema.yaml` takes an optional `geometry:` block, the size of the
  model in metres: `length_m`, or `width_m` and `height_m`.
- `H61A0` declares `geometry.length_m: 3`, the length of the product.

### 2026-09-22

#### Added

- `capabilities.segments.groups`: a zone count under the LED count, which the
  DMX bridge lays out. See [`docs/dmx.md`](docs/dmx.md) 1.2.
- `H6022` declares `segments.groups: 15`, and serves a 48-channel `segment`
  personality beside its 399-channel `pixel` one.
- **Breaking:** `H61A0` declares `segments.groups: 15`, so its `segment`
  personality goes from 32 to 48 channels. Repatch the fixture, rewrite the cue.
- `H61A0`: the `status` reply reports whether the `lan` raw segment channel
  is armed (`0xB2` payload `01`).
- `H6022` and `H61A0`: a `colortemp` ends the armed segment channel, by eye.
  The `H6022` shows dark on the arm that follows.
- `H6008`: the raw segment channel renders nothing on the bulb, with every
  frame and length encoding tried.

#### Fixed

- `H6022` records its `ble` zone width, 15, under
  `measurements.ble.addressable_zones`, the name the SDK reads.

### 2026-09-20

#### Added

- `H6022`: `measurements.frame_rate` for `lan` at 132 zones. A `lan` stream
  runs at the measured rate instead of the fallback.
- `H6022`: the lamp answers no `devStatus` while the segment channel is
  armed, so fire-and-verify reports nothing while a stream runs.

### 2026-09-17

#### Added

- `catalog.json` carries a `dmx` block per device: the `lan` personalities and
  their channels, as `govee-dmx profile --json` gives them.
- `H6022`, `H61A0` and `H6008` record commands sent back to back. Two of the
  three drop the third of a burst, and a 1 ms wait loses none.
- `H61A0`: a `turn` sent while the `lan` raw segment channel is armed ends the
  channel. `H6022` keeps it.

### 2026-09-15

#### Added

- `H6022` records `measurements.segment_chain`. Its LED chain folds back at
  each ring, so a client that paints a grid reverses every second ring.

### 2026-09-14

#### Added

- `notes_append:` in `overrides:` adds a fact after the family note instead
  of restating it. See [`devices/schema.yaml`](devices/schema.yaml).
- `cloud-music` family: the documented `musicMode` capability. `H6022` and
  `H61A0` include it.

#### Changed

- `H6008`, `H6022`, `H6114` and `H61A0`: 23 overrides append to the family
  note. A sentence that a replacement dropped is back.
- `range: <capability>.<parameter>` on an integer argument replaces
  `range: capability`, so the bounds of any capability reach an argument.
- `range:` is optional on an integer argument. Leave it out only on a mode
  that refuses a value it does not accept.
- `H6022` and `H61A0`: the `cloud` `music` entry declares no bound for
  `effect`. The set differs per model, and the API refuses an unknown value.

#### Removed

- `H61A0`: two `cloud` vectors that expected music effect 0 or 12 to be
  refused before the request. The API answers them now.

### 2026-09-13

#### Added

- Nine shared command tables in `devices/families/`, from `lan-documented` to
  `cloud-segments`.
- `range: capability` takes the bounds of an integer argument from the
  model's `capabilities:`. See [`devices/schema.yaml`](devices/schema.yaml).
- `overrides:` patches one field of an included command: a bound, the
  `notes:`, or `drop:`.
- `H6022`, the Table Lamp 2, over `lan`: power, brightness, color, white and
  the segment channel. The mode is `capped`.
- `H6022` declares 132 zones, 12 per ring over 11 rings. The firmware drops a
  frame that names more zones.
- `H6022` over `ble`: power, brightness, color, white, 15 zones, per-zone
  brightness and music. The mode is `full`. A zone edge falls inside a ring.
- `H6022` declares `segment_brightness` over `ble`. Trap: the level frames
  apply in the masked sub-mode alone.
- `H6022` over `cloud`: power, brightness, color, white, 15 zones (zone 0 at
  the base) and four music effects. The mode is `capped`.
- `H6022` over `cloud` refuses a value out of range with 400, where `lan` and
  `ble` clamp in silence.
- `H6022` conformance vectors for every `lan`, `ble` and `cloud` entry, with
  no capture. Each command was exercised on the unit through the CLI.
- `H6022` includes `ble-wifi-provision`. The lamp asks for the endpoint block
  and acknowledges the transfer.
- `H6008` includes `ble-wifi-provision`, so `provision_wifi()` puts the bulb
  on Wi-Fi, even while it is on a network and bound to an account.
- `H6008` provisioning vectors: the endpoint read and the wake come from a
  capture, the two transfers from the layout.
- `chunk:` takes a `reply:`, the acknowledgement a whole transfer expects, and
  an argument marked `role: ack_status` reads the status out of it.

#### Changed

- `H6008`, `H6022`, `H6114` and `H61A0` take their shared commands through
  `include:`. The conformance vectors show that the bytes are unchanged.
- `H6008` and `H6022` include `cloud-openapi`, with white bounds of 2700 to
  6500 K through `range: capability`.
- `H61A0`: the masked color entry is `segment_color`, as on `H6022`, in place
  of `color`.
- The `aa 06` read is `read_version_06` and `aa 07 03` is `read_version_0703`
  on every file. Neither names the soft or the hard version.
- `H6008` and `H6022`: `verified:` records what the four version reads answer.
- `ble-wifi-provision` reads `A1 11 <status>` after both transfers, so a
  device that refuses the credentials is reported as refusing them.
- `H6008` over `ble`: the unit encodes the link (`docs/protocol/ble.md` 9).
  It carries `power`, `brightness`, `color` and `colortemp`, and is `full`.
- `H6008`: `color` and `colortemp` over `ble` share sub-mode 13, from frames
  exercised on the unit. `host_color` keeps the host color channel.
- `H6008`: `verified:` records the encoded `ble` link on firmware 1.01.25,
  each command read back.
- `H6008`: the firmware always fades from one color to the next. No frame
  tried turned the fade off.

#### Removed

- `documented:` from every command entry, `devices/schema.yaml` and
  `catalog.json`. `docs/protocol/<mode>.md` describes an undocumented command.

### 2026-09-12

#### Added

- `H6008`, Smart LED Bulb RGBWW: power, brightness, color, white and both
  status commands over `lan`, verified on two units, from captured frames.
- `H6008` over `cloud`: the same commands, exercised against a live account.
  Both modes reach every capability it has.
- `H6008`: `colortemp` is 2700-6500 K over `lan` and `cloud`, measured on both
  units. The firmware clamps a value outside it in silence.
- `H6008`: the firmware stores the brightness byte it gets, and 200 reads
  back as -56. The codec refuses 0, 101 and 200.
- `H6008` lists `H6004`, `H6006`, `H6009`, `H600A` and `H6010` as
  `candidate_aliases`. Nobody verified one.
- `H6008` over `ble`: `host_color` (`docs/protocol/ble.md` 8), from captured
  frames, and `channel_probe`. Both units answered alike.
- `H6008`: `measurements.ble.render_hold_ms` and `write_drain_ms`. No read
  reports the `ble` color render, and the stored brightness scales it.
- `<sum>` in a `frame:` layout: the low byte of the sum of the bytes before
  it. A layout carries `<sum>` or `<xor>`, never both.
- `measurements.ble.render_hold_ms`: how long a firmware holds a host color
  before it returns to its stored state.
- `measurements.arm_settle_ms`: the delay after the arming frame before a
  paint renders. A file without it gets a default above zero.
- `H61A0`: `gradient` under `cloud` (`role: segment_gradient`) carries the
  setting alone and changes no color.
- `H61A0`: `verified:` records `segment_gradient` over the three modes. Over
  `lan`, the interpolation wraps from the last zone back to the first.
- `H61A0`: a `ble` command ends the `lan` raw segment channel, and the unit
  shows its stored color. See `docs/protocol/state.md` 6.
- `H61A0`: `arm_settle_ms: 50`, measured over `lan`.
- The `music` role, with `effect`, `sensitivity`, `soft` and `color_mode`.
  `color_mode`, `red`, `green` and `blue` come together or not at all.
- `H6114` and `H61A0` claim `role: music` under `ble`, and `H61A0` under
  `cloud`.
- The music effect identifiers belong to the mode: the `cloud` enum runs 1 to
  11, and the `ble` frame takes its own codes.
- The `color_temp` role, with `color_temp`, `white_red`, `white_green` and
  `white_blue`. A zone mask on it must be bounded.
- `H61A0` claims `role: color_temp` over `lan`, `ble` and `cloud`. Every step
  of the declared range renders on all three.
- `H61A0`: over `ble`, the mask must name all 15 zones. With the 10 of the
  phone controller, the last third of the rope stays dark.
- `H61A0`: the firmware renders no temperature over `ble`, so the entry marks
  the white components and the zone mask that the host sends.

#### Changed

- `modes.<mode>.support` takes `capped`: every name under `unreachable` is
  `transport`.
- `partial` means that a name under `unreachable` is `unimplemented` or
  `unprobed`. `cargo test` checks the level against the reasons.
- `H61A0` is `capped` over `lan`: that transport carries no music command
  and no per-segment brightness.
- `H6008` declares no `music`: the bulb has no microphone. `lan` and `cloud`
  are `full`.

### 2026-09-11

#### Added

- `${<name>:rgb24}` in a `cloud` `payload:` packs the one triple of an
  `rgb_list` into 0xRRGGBB. A list of another length is an error.

#### Changed

- `H61A0`: `segment_color` under `cloud` claims `role: segment_color_masked`
  and takes `colors` and `zones`, as over `ble`.
- Over `cloud`, a stream sends one request per color, and the API takes one
  request per device every 6 s. See `docs/protocol/cloud.md` 5.

### 2026-09-10

#### Added

- The `power`, `brightness` and `color` roles, with `red`, `green` and
  `blue`. `H61A0`, `H6114` and `cloud-openapi` claim them.
- A `zones` argument in a `cloud` `payload:`: the array of zones that a
  segment capability writes, in place of a mask.
- `H61A0` over `cloud`: `segment_color` and `segment_brightness` on zones 0 to
  14. Neither claims a painting role, so no stream opens over this mode.
- `H61A0` over `cloud`: `music`, `effect` 1 to 11 and `sensitivity` 0 to 100,
  on the microphone of the device. See `docs/protocol/cloud.md` 6.
- `H61A0`: the two single-zone and the three `music` vectors of `cloud` were
  applied on the unit through a live account.
- `H61A0`: `measurements.zone_0_end: controller`, established over `cloud` on
  that unit only.
- `${name:mask32}` in a `frame:` layout: four bytes of zone bits, least
  significant bit first. See `docs/protocol/ble.md` 2.4.

#### Changed

- `H61A0`: `modes.cloud` is `full`. `segments`, `segment_brightness` and
  `music` are verified against a live account.
- `H61A0`: `modes.lan` lists `music` unreachable for the `transport` reason.
  See `docs/protocol/lan.md` 2.4.

### 2026-09-09

#### Added

- `measurements.ble.write_drain_ms`: how long `ble` holds a link open after
  the last write. A link dropped sooner loses the frame in silence.
- `H61A0` records `measurements.ble.write_drain_ms: 50`.
- `cloud-openapi` family: `power`, `brightness`, `color`, `colortemp` and
  `status` over the documented API. Verified on `H61A0`, which includes it.
- The `cloud:` command table: an entry names one `capability:` and its
  `payload:`, or a `role: status` with its `reads:`.
- `${r,g,b:rgb24}` in a `payload:` packs the three channels into one integer.
- `tests/fixtures/golden/cloud/H61A0.json`: vectors worked out from the
  documented API, not from a capture.

#### Changed

- `H61A0`: `modes.cloud` claims `power`, `brightness`, `color` and
  `colortemp`, verified against a live account. `modes.ble` becomes `full`.
- A device stores its color through a power off, and `power` on restores it.
  `power` on is not a full state write. See `docs/protocol/state.md`.

#### Removed

- **Breaking:** the `scenes` capability and its commands, on `H6114` and
  `H61A0`. A file that declares `scenes:` gets no SDK support.
- **Breaking:** `capture:` on a command. Give the provenance in the `source`
  of the conformance vector under `tests/fixtures/golden/`.

### 2026-09-07

#### Added

- `devices/families/` and `include:`: a device file names a shared fragment.
  A missing fragment or a command declared twice is an error.
- `devices/families/ble-wifi-provision.yaml`: the four entries that
  `provision_wifi()` runs. `devices/H61A0.yaml` includes it.
- `wifi_link_start` wakes the Wi-Fi module before provisioning. On `H61A0`,
  the module answered no transfer before it.
- The roles `wifi_link`, `wifi_api_type`, `wifi_provision` and
  `wifi_provision_with_api`, which the SDK runs in order.
- `H61A0`: `music_effect`, the chunked music channel (`0xA3` `0x41`). Six
  effects rendered, and none is matched to its label in the phone controller.
- `H61A0`: the parameter tail of `music_effect` is `bytes` that the codec does
  not check, so the no-clamp rule does not hold there.
- `docs/protocol/ble.md` 6 describes how a `0xA3` transfer is cut into frames.
- `devices/H61A0.yaml` over `ble`, verified on the unit: power, brightness,
  color, color temperature, zones, seven `0xAA` reads and `status`.
- `H61A0`: `modes.ble` is `partial`, with 15 zones by mask against the 42
  LEDs of `lan`.
- Wi-Fi provisioning as two chunked entries, with and without the API block.
  Only the first was sent, and it put a unit on a network.
- `measurements.ble`: the read round trip, the write rate, the burst that
  stalls the firmware and for how long, and the zone count, on the 3 m unit.
- `tests/fixtures/golden/ble/H61A0.json`: vectors for every `ble` command,
  with refusals that prove an out-of-range value is an error.
- `devices/schema.yaml`: the `ble` command shape, with `reply:`, `body:` and
  `chunk:`. The schema revision stays 1.
- A build older than this one encodes a `chunk:` command to nothing. Use a
  catalog no older than the SDK that reads it.
- `H61A0`: `music` over `ble`, sub-mode 19, on the microphone of the device.
  `effect` 0 to 7 renders, and 8 to 15, 50 and 255 render nothing.
- `H61A0`: no `music` identifier maps to a named effect. `sensitivity` runs
  0 to 99, and no difference between values was seen.
- `H61A0`: `read_mode` (`aa 05`) answers the live sub-mode. It echoes what
  was written, even an identifier that renders nothing.
- `devices/H6114.yaml`: an RGB car strip, 48 LEDs in one color. It has
  Bluetooth only, so `lan` and `cloud` are `none`.
- `H6114`: `ble` is `full`, verified on the unit: power, brightness, color,
  scenes, music and four reads.
- `H6114`: color is sub-mode 13, with a kelvin field. Sub-modes 2, 3, 14, 17
  and 22 answer success and are ignored.
- `H6114`: `music` is sub-mode 19. `effect` 0 and 1 render, 2 is a fixed
  white, and 3 to 7 leave the strips dark. `sensitivity` runs 1 to 100.
- `H6114`: the firmware reads back a `music` value past every range. Turn the
  device off between two effects: one that renders nothing keeps the last.
- `H6114`: `brightness` takes the whole byte, 0 to 255. At 0 the strips are
  dark and the device reports itself on.
- `H6114` declares no `colortemp`: the firmware renders no temperature.

#### Changed

- `read_dynamic_api` also reads the hidden-network flag. A device that answers
  1 takes a trailing byte that no entry encodes.
- `H61A0`: `modes.ble` records Wi-Fi provisioning as working.
- `H6114`: the music frame declares `soft`, 0 to 1. The unit reads it back,
  and both values render the same.
- `H61A0`: the `ble` entry `fade` becomes `gradient`, `role: segment_gradient`,
  the zone interpolation: a hard edge at 0, a blend at 1.
- The two firmware version reads declare `${version:ascii:17}`. Both failed
  before: a read to the end of the frame took in the checksum.
- `measurements.ble.write_budget_hz`: the rate that `ble` paces writes to. It
  must stay at or under `sustained_writes_hz`, and `cargo test` checks it.

### 2026-09-05

#### Added

- `devices/schema.yaml`, schema revision 1: the device-file format, with
  `payload:` for a JSON command and `frame:` for a raw frame with its XOR.
- `devices/H61A0.yaml`, the first device file, verified at firmware 2.06.02:
  the documented LAN commands, four undocumented ones and 3 m measurements.
- `H61A0`: `candidate_aliases` lists the other lengths of the product, which
  are not interchangeable.
- Capabilities per mode, with a reason for each one that a mode does not
  reach: `transport`, `unimplemented` or `unprobed` (the default).
- `role:` on a command and an argument names what the SDK sends and fills, so
  a file can name its arguments freely.
- Conformance vectors under [`tests/fixtures/golden/`](tests/fixtures/golden/)
  for every command, whose `source` says capture or documented layout.
- `cargo run -p xtask -- compat` generates the two tables in
  [`docs/compatibility.md`](docs/compatibility.md) from the catalog.
