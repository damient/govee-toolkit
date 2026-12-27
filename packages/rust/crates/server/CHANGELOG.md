# Changelog

Changes to `govee-toolkit-server`, the crate of the `govee-server` binary in
`packages/rust/crates/server`. It releases under `server-vX.Y.Z`. The policy
is [`../../../../docs/versioning.md`](../../../../docs/versioning.md).

## [0.9.0] — 2026-12-27

### Added

- Carries Studio 26.12.2: see
  [`apps/studio/CHANGELOG.md`](../../../../apps/studio/CHANGELOG.md).
- The `error` of a device in the answer of `POST /api/apply` carries
  `offline`: `true` for a device that does not answer now.
- `POST /api/player/press` plays a Stage scene, or pauses or resumes it when a
  player holds it ([`docs/server.md`](../../../../docs/server.md)).

### Fixed

- A remote action that plays a Stage scene reaches the audio output of the room
  of the scene, not the default one.
- `GET /api/events` sends a comment line when it opens. Behind a proxy that
  waits for the first byte, the stream took 15 s to open.
- Over `lan`, a change of several values is verified after its last command,
  with `govee-toolkit` 1.25.1. Some devices lost the last value.

## [0.8.1] — 2026-12-26

### Fixed

- Carries Studio 26.12.1: see
  [`apps/studio/CHANGELOG.md`](../../../../apps/studio/CHANGELOG.md).
- A status, a scan, a scene list, or the start of a fade or of DreamView tries
  again once when a catalog update or a reload closes the SDK during it.
- An error with the code `released` answers 503
  ([`docs/server.md`](../../../../docs/server.md#errors)).
- `POST /api/provision/{endpoint}` answers 503, not 500, when the light stops
  answering while the Bluetooth link opens.
- A fault report replaces a UUID with `<uuid>`: macOS names a Bluetooth light
  by one.

## [0.8.0] — 2026-12-20

### Added

- Carries Studio 26.12.0: see
  [`apps/studio/CHANGELOG.md`](../../../../apps/studio/CHANGELOG.md).
- A `tree` of `stages.json` takes `foliage`, the shape of its crown:
  `round`, `cone`, `cylinder` or `box`, and `leaf`, what covers it:
  `broad` or `needle`
  ([`docs/stage.md`](../../../../docs/stage.md#stagesjson)).
- A light of a chain with `facings`, such as a flood light, lights its whole
  beam for the effects. The engine renders one pixel each 25 cm from the
  light to the first wall, floor or ceiling, and the brightest gives the
  color of the light. Outdoors, a beam within 30 degrees of level gives the
  light pixel alone, with `px.level` set, so that a spatial effect can leave
  it black ([`docs/stage.md`](../../../../docs/stage.md#beams)).
- A light of `stages.json` takes `free`, a `path` that follows the real light
  off the 25 cm grid, and `along`, the place of each joint along the light.
  With `along`, the pixels between two joints fill the line between them,
  whatever its length. The check refuses an `along` that does not give one
  place from 0 to 1 per joint, in order
  ([`docs/stage.md`](../../../../docs/stage.md#stagesjson)).
- `POST /api/trace/light`, `DELETE /api/trace/light` and
  `POST /api/trace/solve` help trace a strip from one photo of the lit
  light, taken from a camera block. The light shows a hue scale, and `every`
  adds a white LED each `every` LEDs. Corners of the room placed on the
  photo fit the pose, and from 6 corners the focal length too. The server
  never receives the photo. `GET /api/trace/scale` gives the zones and the
  LEDs of a light that does not answer, from the catalog
  ([`docs/stage.md`](../../../../docs/stage.md#trace-from-a-photo)).
- A scene takes `lenses`, the lens of each camera block of the room for
  that scene: `fov` and `portrait`. The check refuses `fov` outside 10 to
  150 ([`docs/stage.md`](../../../../docs/stage.md#top-level)).
- A grid of `pads.json` takes `room`, the ID of its room. The check refuses
  a `room` that is not an ID. A delete of the room removes the `room` of the
  grid and keeps the grid ([`docs/server.md`](../../../../docs/server.md)).
- An object of `stages.json` takes the kinds `shelf`, `chair`, `sofa` and
  `tree`, with `levels` for a shelf, and `leaves` and `trunk` for a tree.
  The check refuses `levels` outside 1 to 20, and `trunk` outside 0 to the
  height of the object
  ([`docs/stage.md`](../../../../docs/stage.md#stagesjson)).
- A plain object of `stages.json` takes `shape`, `cylinder` or `sphere`, and
  a cylinder takes `wall`, the thickness of a hollow cylinder. The check
  refuses a `wall` that is not above 0 and below half of the thinner side.
- An object of `stages.json` takes the kind `camera`, with `facing` for its
  aim, `fov`, its vertical field of view in degrees, and `portrait`, `true`
  for a 9:16 frame. The check refuses `fov` outside 10 to 150
  ([`docs/stage.md`](../../../../docs/stage.md#stagesjson)).
- `GET /api/devices` gives `units` and `spacing_m` of a chain of lights. A
  chain in a layout gets the pixels of each light at its joint
  ([`docs/stage.md`](../../../../docs/stage.md#pixels)).
- A chain of lights in `stages.json` takes `facings`, the front of each
  light ([`docs/stage.md`](../../../../docs/stage.md#stagesjson)).
- A layout of `stages.json` takes `outdoor`: the views of Studio draw no
  walls for it ([`docs/stage.md`](../../../../docs/stage.md#stagesjson)).
- A layout of `stages.json` takes `floor`, `flat`, `gravel` or `grass`.
  Without `floor`, the floor is flat
  ([`docs/stage.md`](../../../../docs/stage.md#stagesjson)).

### Changed

- In a `stream` scene, a bulb receives the color of the scene `bulbs.lead`
  seconds early, with or without music, so that its own fade ends near the
  time of the color. A stream keeps the frame of the audio position. A
  change made while the scene plays reaches the lights `bulbs.lead` later
  ([`docs/stage.md`](../../../../docs/stage.md#top-level)).
- With no beat, or after the last beat, a bulb receives a color when its
  color changes, at most one each 0.45 s, and its color again each 2 s.
  Two bulbs that one wave reaches together light together.
- A route that cannot bind the reply port of `lan` answers `port_forbidden`
  with status 503. The statistics skip it.

### Fixed

- `POST /api/devices/{id}/identify` answers 503 when a `lan` light does not
  answer. It answered 200 for a light that is gone. The 503 of both identify
  routes carries `"code": "unreachable"`, and comes without the hold of 5 s
  when no light lit.
- `POST /api/provision/{endpoint}` answers 503 with the code `unreachable`
  when the light does not advertise over `ble`. The statistics skip it.

## [0.7.0] — 2026-12-15

### Added

- Carries Studio 0.7.0: see
  [`apps/studio/CHANGELOG.md`](../../../../apps/studio/CHANGELOG.md).
- The anonymous statistics carry a visitor ID (`uid`) on each event. The
  server keeps it in `stats-id` and deletes it when the statistics go off
  ([`docs/stats.md`](../../../../docs/stats.md#the-visitor-id)).
- A route that cannot bind the reply port of `lan` answers the code
  `port_forbidden`, with status 500.
- A `ble` scan answers `no_radio`, with status 503, when the machine has no
  Bluetooth radio or service, or the radio is off. The statistics skip it.
- `GET /api/library` gives `played` for each scene: the time of its last
  load in the player. The server keeps it in `played.json` of the work folder
  ([`docs/stage.md`](../../../../docs/stage.md#storage)).

### Fixed

- A light that `ble` does not reach, or a `lan` send with no route, is
  offline: 503, or `"online": false` for a status. The statistics skip it.
- The player renders an effect module from its import or its deletion in
  `/api/library/effects`, in the scene that it holds, with no new load.

## [0.6.0] — 2026-12-13

### Added

- Carries Studio 0.6.0: see
  [`apps/studio/CHANGELOG.md`](../../../../apps/studio/CHANGELOG.md).
- DreamView streams the colors of a screen or of an audio source to the
  lights over `lan`: `/api/dreamview`
  ([`docs/dreamview.md`](../../../../docs/dreamview.md)).
- DreamView `screen` mode maps a display on a grid or on the 3D layout of a
  room. `screen.display` `browser` takes the frames of a browser.
- DreamView `music` mode runs one of 15 effects on the beats of an audio
  output or input, per light or over the room (`music.mapping` `room`).
- A light streams the `reactive_zones` of its device file. A light with no
  segment channel takes `color` commands, 2 per second at most.
- While DreamView is on, it owns every light: a route that sends to a light
  answers 409 `dreamview`.
- An object of a stage layout takes `"kind": "screen"`, the screen that
  DreamView maps.
- The `capture` feature, on by default, reads the screen and the sound of
  the computer, built into the server. On macOS, the build needs the Xcode
  command line tools. Screen capture code from govee-mirror by Replica-, MIT.
- Autopilot runs programs on the lights of a room, by hand or on a schedule:
  `/api/autopilot` ([`docs/autopilot.md`](../../../../docs/autopilot.md)).
- Autopilot runs one program per room at the same time. A change by a user
  takes only the parts that it changes, and `/api/autopilot/release` gives
  them back.
- Remote access runs listed actions of Studio from a relay: `/api/remote`
  ([`docs/remote.md`](../../../../docs/remote.md)). No route answers the key.
- An access code of 6 digits protects the server on the network:
  `/api/access`. A client on the server's machine needs no code.
- `POST /api/basic-scenes/{id}/play` plays a basic scene, music included,
  in one request.
- A room takes an `audio` output, and each output has a player. The routes
  of `/api/player` take `?room=` or `?device=`. `GET /api/players` lists them.
- `DELETE /api/rooms/{id}` deletes a room with what names it.
  `GET /api/rooms/{id}/links` counts it first.
- Transitions: `transition` of `POST /api/apply` and `transition_ms` in
  `server.json`, 0 to 3000 ms.
- `GET /api/devices` gives `reachable` for each device.
- `X-Studio-Origin` on `POST /api/apply` names the origin of a change, and
  the `applied` event carries it.
- Anonymous statistics: `/api/sts` ([`stats.md`](../../../../docs/stats.md)).
  `stats` in `server.json`, `GOVEE_STATS=off` and `DO_NOT_TRACK=1` stop them.
- `Options::awake` and `Awake`: a signal that is on while a program runs.
- At build time, `GOVEE_NO_UPDATE_CHECK` turns off the update check,
  `GOVEE_HTTPS_PORT` adds an HTTPS port, `GOVEE_SHARE_URL` sets `/api/share`.

### Changed

- **Breaking:** `GET /api/backup` answers a zip of `backup.json` and the work
  folder. `?content=` picks the groups. Read the zip in place of the JSON.
- `POST /api/backup` takes the zip, or the JSON of an older server, and
  writes only the groups that it lists.
- **Breaking:** `/api/live` is `/api/pads`, in `pads.json`. The server moves
  `live.json` at the start. Use the new path.
- Every client that the server admits can use every route: Wi-Fi, catalog,
  backup, reset, sharing and the work folder answer no 403.
- A `stream` scene shows black for the lead-in and the stop only with
  `"blackout": true` on `POST /api/player/load`.
- The preview of a `cues` scene paints a scene of the device in the colors of
  its palette.
- The `applied` event of a paint of zones gives `zones` by device ID.

### Fixed

- A scene with music ends at the end of its track. The player stayed in
  `playing` on the last frame.
- A light of a basic scene takes back its `scene`, `hue`, `music` and
  `zones`. The status gives `music_change` and `zones`.
- `GET /api/devices/{id}/status` answers `online: false` for a light that
  left the network, in place of 500.

## [0.5.0] — 2026-12-08

### Added

- Carries Studio 0.5.0: see
  [`apps/studio/CHANGELOG.md`](../../../../apps/studio/CHANGELOG.md).
- The server checks for a catalog release 30 s after the start, then once a
  day, and applies a newer catalog at once. It reloads the device facts and
  the music effects and starts the SDK again: a scene that plays stops.
  `catalog_updates` in `server.json` turns the check off.
- `GET /api/catalog`, `PUT /api/catalog` and `POST /api/catalog/update`: the
  catalog in use, the switch of the daily check and a check now.
- `GET /api/settings` and `PUT /api/settings` give `server.local`: true when
  the client runs on the computer of the server.

### Changed

- The device facts and the music effects come from the catalog in use: the
  catalog release that `govee catalog update` installs, when it is newer than
  the embedded catalog.

### Fixed

- `govee-server` builds with one transport alone, with no warning.

## [0.4.0] — 2026-12-07

### Added

- Carries Studio 0.4.0: see
  [`apps/studio/CHANGELOG.md`](../../../../apps/studio/CHANGELOG.md).
- `stage`: the scene engine of Stage. It runs Luau effects in a sandbox
  ([`docs/stage.md`](../../../../docs/stage.md)). Its API is not stable.
- `/api/player` and `/api/player/ws`: the player of Stage. It plays the audio
  on this computer (feature `audio`) and streams the lights over `lan`.
- `/api/library`: the tracks, the scenes and the effect modules of the work
  folder. A deletion goes to the trash of the system.
- A Stage scene takes `duration` with no track, `mode` (`stream` or `cues`)
  and `favorite`.
- `POST /api/player/load` takes `mix` and `repeat`. `POST /api/player/lift`
  stops the scene and keeps the track.
- `/api/stages` keeps the 3D layout of each room.
  `GET /api/stages/{room}/pixels` gives its pixels.
- `/api/basic-scenes` and `/api/live` keep the basic scenes and the grids of
  Live. `active` is the same for every client.
- `GET /api/devices/{id}/scenes` lists the library scenes of a device, with
  their icons and `tones`. `POST /api/apply` takes `hue` with `scene`.
- `features.music` lists the music effects of a device with their controls.
  `POST /api/apply` takes `music`.
- The status and the `applied` event carry the last `scene`, `hue` and
  `music`.
- Wi-Fi setup: `/api/wifi`, `/api/scan/ble`, `/api/scan/lan/{id}`,
  `POST /api/ble/{endpoint}/identify` and `POST /api/provision/{endpoint}`.
- `/api/devices` and `/api/scan` give `category` and `length_m`.
- The `work_folder` setting, and `router_with_ble()`.

### Changed

- The settings of the server move from `studio.json` to `server.json`, which
  the server migrates at start. The file is `0600` when it holds a network.
- **Breaking:** `Storage` adds `work` and `trash`.
- On Linux, the `audio` feature needs the ALSA headers.

### Fixed

- `POST /api/apply` with `power`, `brightness` and `color` sets the color.
  The light dropped the third command, and the answer said `ok`.

## [0.3.0] — 2026-11-29

### Added

- Carries Studio 0.3.0: see
  [`apps/studio/CHANGELOG.md`](../../../../apps/studio/CHANGELOG.md).
- `POST /api/welcomed`: Studio sends it after its welcome. `Options` takes
  `welcomed`, a `Welcomed` that the desktop app waits for.

### Fixed

- On macOS, a scan reaches the lights after the user gives the local network
  access.

## [0.2.0] — 2026-11-28

### Added

- Carries Studio 0.2.0: see
  [`apps/studio/CHANGELOG.md`](../../../../apps/studio/CHANGELOG.md).
- `GET /api/events` streams server-sent events: `applied`, `changed`, and
  `status` for a status read with `X-Studio-Share`.
- `POST /api/apply` takes `scene` (a name or a code of the cached library),
  `draw` (one color per LED) and `segment` as `{ "colors": [...] }`.
- The status adds `features.draw` (the LED count and the grid) and `drawing`,
  the last `draw` sent.
- `/api/presets` keeps the presets of Studio in `presets.json`. A backup
  carries them, and `POST /api/reset` takes `presets`.
- `server` of `GET /api/settings` adds `desktop` (the desktop app version,
  or `null`) and `os`. `Options` takes `desktop`.

### Changed

- **Breaking:** `GET /api/devices/{id}/status` answers 200 and
  `"online": false` for a device that does not answer, in place of 502.
- **Breaking:** the server drives every light over `lan` alone.
  `GET /api/devices` leaves out an entry of `config.yaml` with no `lan`.
- An SDK error gets the HTTP status of its `code`, with `code` in the body
  (see "Errors" in the README). `identify` answers 503 in place of 502.

### Fixed

- `features.segments` gives the zone count on `lan` for the H6022 and the
  H61A0, and `segment` paints there.

## [0.1.0] — 2026-11-23

### Added

- `govee-server` serves Studio: the API under `/api` and the web UI that the
  binary carries, on `127.0.0.1:4080`. `--web <directory>` serves another copy.
- `GET /api/devices` lists the devices of `config.yaml`, and `PUT
  /api/devices` adds, renames or removes them. `GET /api/scan` scans `lan`.
- `GET /api/devices/{id}/status` reads the state of a device, its
  `brightness_range` and its `features`.
- `POST /api/devices/{id}/identify` runs `govee identify` on one device.
- `POST /api/apply` changes a list of devices in one call: power, brightness,
  color, white, zones and gradient. A level out of the bounds is an error.
- `GET` and `POST /api/share` open the server to the network. Sharing is off
  by default, and only a loopback client can switch it.
- `GET` and `PUT /api/settings` read and change the settings of Studio and its
  `favorites`, in `studio.json`. `/api/rooms` keeps the rooms in `rooms.json`.
- `/api/backup` exports and imports the files and the API key in one JSON
  file. `/api/backup/restore` undoes the last import.
- `POST /api/reset` restores the defaults. Only a loopback client can export,
  import, restore or reset.
- `serve` takes a `std::net::TcpListener` and `Options`. `Options::storage`
  and `Storage` choose the folder of the files.
- `govee-server` warns on stderr while `~/.config/govee-toolkit` is in use or
  ignored, on macOS and Windows.
