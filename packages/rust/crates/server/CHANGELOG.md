# Changelog

Changes to `govee-toolkit-server`, the crate of the `govee-server` binary in
`packages/rust/crates/server`. It releases under `server-vX.Y.Z`. The policy
is [`../../../../docs/versioning.md`](../../../../docs/versioning.md).

## [Unreleased]

### Added

- A pad of Live takes the kind `action`, with `action` set to `on`, `off`,
  `pause` or `stop`. Studio runs it.
- A Stage scene takes `favorite`: Studio shows a favorite scene on Home and
  in the menu bar panel. `GET /library` gives the `favorite` of each scene,
  and a copy of a scene is not a favorite.
- A Stage scene takes `mode`: `stream` (the default) or `cues`. A `cues`
  scene holds `cues` (`{id, row, at, only, label, set}`, with `set` the
  values of `POST /api/apply`) in place of layers, and opens no stream: the
  player sends the native commands of each cue over `lan`, each
  `lights.<id>.lead` early. Play, seek and the live edit send the state at
  `t`, and the stop puts each light back. `POST /library/scenes` and
  `POST /library/tracks/{track}/scenes` take `mode`, and `GET /library`
  gives the `mode` of each scene. A write that changes the mode gets 409.
- `GET /api/devices/{id}/scenes` gives `tones` for a scene that has color
  choices: `{hue, colors}`, with up to 5 `"#rrggbb"`. `POST /api/apply`
  takes `hue` with `scene`, and refuses `hue` with no `scene` with 400.
  `GET /api/devices/{id}/status` and the `applied` event give the `hue`
  of the last `scene`.
- `GET /api/scan/ble/added` lists the lights of `config.yaml` that a `ble`
  scan hears, as `{id, endpoint, identify}`, to give them a new network.
- `GET /api/scan/lan/{id}` answers `{reachable}` when the light answers a
  `lan` scan, or `false` after 60 s.
- `POST /api/provision/{endpoint}` takes `search: false`: the answer comes
  after the join report, with no search on `lan`.
- `features.music` of the status lists the music effects of the device:
  the code, the effect key, its names by language and its `controls`. A
  model with no table gets one effect per value of the range, with no name.
  `controls` gives the fields of the single frame that the effect takes, or
  the color list and the params of the chunked transfer, with the bounds
  worked out for the LED count of the device. An effect that needs the
  transfer is listed on a mode with a `music_transfer` entry only.
- `POST /api/apply` takes `music`: `{effect, sensitivity, color, soft,
  colors, params}`. An effect that needs the transfer goes out through
  `music_with()`. The status
  and the `applied` event carry `music`, the code of the last effect that the
  server sent, or `null` after another change.
- `GET /api/devices/{id}/scenes` lists the library scenes that the device
  plays. The cache lasts 7 days, then a fetch runs in the background.
- A fetch that fails keeps the cached library. `features.scene` of the
  status tells whether the device has a scene entry.
- `GET /api/devices/{id}/scenes/{code}/icon` serves the icon of a scene
  from the cache, and fetches an icon that it does not hold. 404 on a fault.
- The status and the `applied` event carry `scene`: the last scene that the
  server sent to the device, or `null` after a drawing or a solid change.
- `/api/live` keeps the grids of Live in `live.json`. A grid has a name, a
  size of up to 8 × 8 cells and its pads. A pad names a basic scene, a
  Stage scene or a track. A write sends `changed` with `live`.
- `POST /api/player/load` takes `"mix": true`: a scene with no track and a
  track alone play together, the track under the scene. `under` in the
  state names the track. At the end of the scene, the track goes on alone.
  `POST /api/player/lift` stops the scene and keeps the track.
- A layer of a Stage scene can have an empty `effect`. It paints nothing
  and reports no fault. The live editor of Studio adds such a layer, and
  the user picks the effect after.
- A Stage scene can have no track. It lives in `scenes/` of the work
  folder, gives its `duration` in seconds, and has its own routes under
  `/api/library/scenes`. `/api/library` lists these scenes in `scenes`.
  `POST /api/player/load` with a `scene` and no `track` plays it with no
  audio, on a clock of its duration. Its music has no beat and no event,
  every band reads 0, and the beat grid runs at 120 BPM. A beat grid with
  no mark keeps its `phase` from 0 to 1, and so does a grid before its
  first mark.
- A write of a scene through `/api/library` reaches the player when the
  player holds that scene: the player renders the new scene from now.
- A seek renders the 1.5 s before its time, so that the frame held in a
  pause shows the colors of the scene, not a dark room.
- The setting `work_folder` of `/api/settings`: the folder of the tracks,
  the scenes and the effects of Stage. The default is `Govee Studio` in the
  documents folder. Only a client on this machine can change it. It is kept
  in `studio.json`, a backup carries it, and a reset keeps it.
- `/api/stages` keeps the 3D layout of each room in `stages.json`. A room
  that goes takes its layout with it. A backup carries `stages`, and a reset
  of the devices removes every layout.
- `/api/library` lists the tracks, their scenes and the effect modules of
  the work folder. `POST /api/library/tracks` imports a track as multipart,
  the audio answers range requests, a scene is created, copied, replaced
  after a check and deleted, and an effect module is imported, exported and
  deleted. A deletion moves the item to the trash of the system.
- `stage`, the scene engine of Stage (`docs/stage.md`): the models of a
  scene, a track, `music.json` and `stages.json` with their checks, the
  pixels of a room, the reads of the music data, the compositing, and the
  host of the effect scripts. An effect is a Luau script that the server
  compiles with `mlua` and runs in a sandbox, one virtual machine per
  layer, with a time limit per call and a memory limit. Its API is not
  stable.
- The effect scripts of Stage resolve their parameters with three globals.
  `events(on, t0, t1)` takes any `event` value: a kind, `[[t, strength],
  ...]` or `{ words, add }`. `thinner(gap)` keeps one event per gap (seconds,
  `beat` or `bar`). `origin(light, n)` gives the point of a `light` value,
  and walks `cycle` with `n`.
- `/api/player` and `/api/player/ws`: the player of Stage. It renders with
  the `stage` module, plays the audio on this computer (feature `audio`,
  on by default: mp3, wav, flac, ogg and m4a through `symphonia`, under
  MPL-2.0), and drives the lights of the room
  over `lan`. `/api/events` sends `player` after each change of state.
  `POST /api/player/load` without `scene` plays the track alone: the audio,
  with no light. `"repeat": true` starts a track alone again at its end.
- `/api/basic-scenes` keeps the basic scenes of Studio in
  `basic-scenes.json`: the state of some lights, an optional track,
  `repeat` and `favorite`. `/api/events` sends `changed` with `basic-scenes`.
- `PUT /api/basic-scenes/active` keeps the scene that a client played last,
  and `GET /api/basic-scenes` gives it as `active`. Every client marks the
  same scene, and a restart keeps it.
- `POST /api/library/tracks` takes an audio file without `music`. The
  server reads the duration from the audio, and the track plays alone.
- `GET /api/stages/{room}/pixels`: the pixels of a room.
- `/api/devices` and `/api/scan` give the `category` of a listed model, for
  example `LED Bulbs`, and `null` for a model that has a device file.
- The manifest of a Stage effect takes the `text` type, and
  `optional = true` for a parameter that can be unset: `null` in a layer,
  `nil` in the script. `default = {}` is the empty list for `colors` and
  `times`.
- `bulbs.lead` of a scene: how early a bulb gets its color before a beat,
  0.25 s by default.
- `GET /api/devices` and `GET /api/scan` add `length_m`, the length of a
  strip from its device file.

- `GET`, `PUT` and `DELETE /api/wifi`: the network that the server puts a
  light on. The answer gives the network name and `saved`. The password stays
  in `studio.json`, which the server then writes with the permissions
  `0600`. Only a client on this machine can change it.
- `GET /api/scan/ble`: the lights of Govee's LAN list that `ble` hears, less
  the ones in the configuration and the ones on `lan`. The address table of
  the host relates the Wi-Fi MAC that `ble` reads to the IP of a `lan`
  device. A light whose advertised name ends with the last two
  bytes of a `lan` identity of its SKU counts as on `lan` too: the address
  table came back empty in the server process on macOS. Each light carries
  `identify`: whether its device file gives power and color over `ble`.
- `POST /api/ble/{endpoint}/identify` runs the walk of `govee identify` over
  `ble` on a light of `/api/scan/ble`. During a setup, it gets 409.
- `POST /api/provision/{endpoint}`: puts one light on the saved network or on
  the one in the body, turns LAN Control on where the device file declares
  it, then looks for the light on `lan` for 60 s: by its Wi-Fi MAC in the
  address table of the host, else as a new identity of its SKU. One light at
  a time.
- `POST /api/reset` takes `wifi`, which deletes the saved network.
- `router_with_ble()`: the router, with the setup routes on a `ble`
  transport that the caller gives.
### Changed

- The README gives the install and what Studio does. The routes, the
  files and the errors of the server move to `docs/server.md`.
- A Stage scene file writes `master`, `bulbs` and `palettes` only when the
  scene gives them. A scene that leaves them out reads their defaults.
- The settings of the server move from the `server` part of `studio.json`
  to `server.json`: the share switch, `work_folder` and the Wi-Fi network.
  `studio.json` keeps the preferences of the interface only. At start, the
  server moves the `server` part of an older `studio.json` to
  `server.json`, unless `server.json` exists. The `server` part of a
  backup is the content of `server.json`, and an older backup imports as
  before. With a network saved, `server.json` has the permissions `0600`
  and `studio.json` holds no secret.
- **Breaking:** `Storage` adds `work` and `trash`.
- The pixels of a room follow the order of the lights in its layout, where
  they followed `rooms.json`. The `seed` of a pixel follows the order in
  which the user placed the lights.
- A pixel and the bounds of the room keep their position, `u`, `h` and
  `angle` as 64-bit floats, and so do `phase` and `total` of the beat and
  bar grids. A shape edge on a pixel center, or a block that moves with
  the beat, lands on the same side as in a 64-bit render.
- A frame of an effect that runs out of time paints nothing. The layer
  stops when this occurs on 5 of its last 10 frames, where one frame
  stopped it: a busy computer took a fast frame past the limit.
- `thinner(gap)` takes seconds as a text, and the empty text keeps every
  event.
- On Linux, the build needs the ALSA headers for the `audio` feature.

### Fixed

- After the last beat of the music, a bulb of a Stage scene takes a color
  each 0.45 s. It kept the color of the last beat to the end of the track.
- `POST /api/player/stop` sends the preview the frame at 0 of a Stage
  scene. The preview held the last frame. A Stage session also renders
  from 0 again after a stop.
- During a pause, the player sends the held frame to the lights each 20 s.
  A light disarmed its stream after about 60 s with no frame.
- `PUT /api/player/output` with `lights` off during a pause applies at the
  next play. The lights went on with the stream.
- A Stage scene sets each light to brightness 100 when the scene gives the
  light no brightness, and the stop puts back the brightness of before. A
  lamp left at brightness 0 by another scene showed the stream almost black.
- After a track plays to its end, a stop and a seek move the player again.
  The player stayed at the end of the track.
- A light that a scene gives no `zones` keeps 20 Hz: the player streams
  fewer zones when the device file measured a lower clean rate for every
  pixel. A lamp of 132 LEDs streams 33 zones at 20 Hz, not 132 at 3 Hz,
  and follows the music.
- The player plays on a Bluetooth output. It asks a buffer of about 50 ms
  inside the range of the device, where it asked 2048 frames, which a
  Bluetooth output refuses. A fault of the audio output gives the cause
  that the system answers.
- A stop or a seek to 0 no longer aborts the server. The seek of the
  sample buffer of rodio overflowed when it fell between the two channels
  of a frame.
- The lights follow the sound that plays: the clock subtracts the output
  delay that the system reports (about 200 ms on a Bluetooth headset).
- `faults` in the state of `/api/player` keeps one fault per light and
  effect, with the last error. A bulb that did not answer added a fault for
  each color that the player sent to it.
- `POST /api/apply` with `power`, `brightness` and `color` sets the color.
  The light dropped the third command, and the answer said `ok`. A `draw`
  behind other changes waits the command gap too.

## [0.3.0] — 2026-11-29

### Added

- Carries Studio 0.3.0: see
  [`apps/studio/CHANGELOG.md`](../../../../apps/studio/CHANGELOG.md).
- `POST /api/welcomed`: Studio sends it when it is past its welcome.
  `Options` takes `welcomed`, a `Welcomed` that the desktop app waits for.

### Fixed

- On macOS, a scan after the user gives the local network access reaches the
  lights: `govee-toolkit` 1.19.1 replaces a refused socket.

## [0.2.0] — 2026-11-28

### Added

- Carries Studio 0.2.0: see
  [`apps/studio/CHANGELOG.md`](../../../../apps/studio/CHANGELOG.md).
- `GET /api/events` streams server-sent events: `applied` after
  `POST /api/apply`, `changed` after a write that changes something.
- `GET /api/devices/{id}/status` with `X-Studio-Share` also sends what it
  read as a `status` event.
- `server` of `GET /api/settings` adds `desktop` (the desktop app version,
  or `null`) and `os`. `Options` takes `desktop`.
- `POST /api/reset` takes `presets`: it removes every preset.
- `POST /api/apply` takes `scene`: a name or a code of the library that
  `govee scenes fetch <SKU>` caches.
- `POST /api/apply` takes `draw`: one color per LED, through `role: draw`.
  `features.draw` of the status gives the LED count and the grid, or `null`.
- `GET /api/devices/{id}/status` adds `drawing`: the last `draw` sent, in
  memory. A color, a white, a segment or a scene sets it to `null`.
- `/api/presets` keeps the presets of Studio in `presets.json`, one per
  `POST`, `PUT` or `DELETE`. A backup carries `presets`.
- `POST /api/apply` takes `segment` as `{ "colors": [...] }`: one color per
  zone, in one datagram.

### Changed

- **Breaking:** `GET /api/devices/{id}/status` answers 200 and
  `"online": false` for a device that does not answer, in place of 502.
- An SDK error gets the HTTP status of its `code`, and the body adds `code`.
  See "Errors" in the README. `identify` answers 503 in place of 502.
- **Breaking:** the server drives every light over `lan` alone.
  `GET /api/devices` leaves out an entry of `config.yaml` with no `lan`.

### Fixed

- `features.segments` gives the zone count on `lan` for the H6022 and the
  H61A0. `segment` paints there by mask and arms no channel.

## [0.1.0] — 2026-11-23

### Added

- `govee-server` serves Studio: the API under `/api`, and the web UI.
  The binary carries the build of `apps/studio`, and `--web <directory>`
  serves another copy. It listens on `127.0.0.1:4080` by default.
  A path outside `/api` with no dot in its last segment is a page of
  Studio: the server answers `index.html` for it, so a reload of `/settings`
  keeps the page.
- `govee-server` writes a warning to stderr at startup while the deprecated
  configuration folder `~/.config/govee-toolkit` is in use or ignored, on
  macOS and Windows.
- `GET /api/devices` answers the devices of `config.yaml` at once, with no
  scan. Each device carries its SKU, its name and the `family` of its
  device file.
- `GET /api/scan` runs a `lan` scan and answers the devices that replied.
  Each device carries the `family` of its device file, the name that
  `config.yaml` gives it now, and `configured`. The SDK starts on the
  first call of either route and reads the configuration file.
- `POST /api/devices/{id}/identify` runs the walk of `govee identify` over
  `lan` for one device: off, green at full brightness for some seconds,
  then off. The call answers when the walk ends.
- `GET /api/devices/{id}/status` asks one device for its state over the
  modes that `config.yaml` enables, and adds `brightness_range`, the
  bounds of brightness that the device file gives for the mode that
  answered, and `features`: whether that mode takes a color, the bounds
  of its white temperature, how many
  zones it paints, and whether it takes the gradient. The zones come from
  the entry `role: segment_color_masked`, and a mode that arms a segment
  channel gets none. The first call for a device that the SDK does not
  know scans until the device answers. A device that does not answer gets
  502.
- `POST /api/apply` changes a list of devices in one call: power,
  brightness, one color, a white temperature, one color over a list of zones, and the gradient.
  Power on goes first and power off last. A level out of the bounds is an
  error, never a clamp. The answer gives one outcome per device. When a
  device fails, the others go ahead.
- The Studio settings keep `favorites`, a list of at most 32 colors.
- `PUT /api/devices` writes the device entries of `config.yaml` in one
  go: `keep` adds or renames, `remove` deletes. An entry with no SKU gets
  the SKU of the request, and a new entry also gets `modes: [lan]`. A name is 64 characters at most. The other keys of
  the file stay, but its comments do not survive the write. A request that
  changes no entry writes nothing.
- `GET` and `POST /api/share` open the server to the network and close it
  again, with a second listener on the network address of this machine.
  Sharing is off by default, and only a loopback client can switch it.
  `studio.json` keeps the switch, and the server shares again at its next
  start. When the network is not up yet, it tries again every 5 s. While sharing is off, the server answers 403 to a client from the
  network. `local` in the answer says that the client is on this machine.
- `studio.json` in the configuration folder keeps the settings of the server
  and the settings of Studio, in a `server` and a `studio` part. Each part
  holds a `version` and `settings`. The server writes it to
  a temporary file and renames it. A file that does not parse stops the
  start.
- `GET` and `PUT /api/settings` read and change the theme, the language and the
  `advanced` switch of Studio. Every client that the server admits can
  change them. The answer adds `server`, the version of the server and of
  `govee-toolkit`, which a client can read only.
- `GET` and `PUT /api/rooms` read and replace the rooms of the lights, in
  `rooms.json`. A room can be empty, and a device can be in more than one
  room. A device that `PUT /api/devices` removes leaves its rooms.
- `GET /api/backup` exports `studio.json`, `rooms.json`, `config.yaml` and
  the API key in one JSON file. Studio names the file with the local date and time.
- `POST /api/backup` imports that file. It checks the whole file, keeps a
  `.import.bak` copy of each file, then replaces them. The API key goes to
  `credentials.env` with the permissions `0600`. An import accepts a version
  of the Studio settings that the table of `src/compat.rs` holds, and tells
  the user to update `govee-server` for a newer one.
- `POST /api/backup/restore` puts back the files from before the last
  import. `GET /api/backup/restore` says whether there is an import to undo.
- `POST /api/reset` puts the Studio settings back to the defaults, removes
  the `devices:` key of `config.yaml` and the rooms, or both.
- Only a loopback client can export, import, restore or reset.
- `Options::storage` and `Storage` choose the folder of these files.
- A write to `config.yaml` (an import, a restore, a reset or `PUT
  /api/devices`) reaches the SDK through `Govee::reconfigure`: the sockets
  and the known devices stay. A change to `catalog`, `lan`, `cloud` or the
  API key starts the SDK again on the next request.
- The server writes its files on the blocking pool of Tokio, away from the
  threads that send to the devices.
- `rooms.json` keeps each device ID in upper case, as the SDK gives it.
- The web UI in the binary carries an `ETag` per file and
  `Cache-Control: no-cache`. A file that did not change gets 304.
- `serve` takes a `std::net::TcpListener`, and `WEB_DIR` names the folder
  that the build embeds. A build with no web UI prints a warning.
