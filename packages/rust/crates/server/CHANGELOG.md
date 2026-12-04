# Changelog

Changes to `govee-toolkit-server`, the crate of the `govee-server` binary in
`packages/rust/crates/server`. It releases under `server-vX.Y.Z`. The policy
is [`../../../../docs/versioning.md`](../../../../docs/versioning.md).

## [Unreleased]

### Added

- `GET`, `PUT` and `DELETE /api/wifi`: the network that the server puts a
  light on. The answer gives the network name and `saved`. The password stays
  in `studio.json`, which the server then writes with the permissions
  `0600`. Only a client on this machine can change it.
- `GET /api/scan/ble`: the lights of Govee's LAN list that `ble` hears, less
  the ones in the configuration and the ones on `lan`. The address table of
  the host relates the Wi-Fi MAC that `ble` reads to the IP of a `lan`
  device.
- `POST /api/provision/{endpoint}`: puts one light on the saved network or on
  the one in the body, turns LAN Control on where the device file declares
  it, then looks for the light on `lan` for 60 s: by its Wi-Fi MAC in the
  address table of the host, else as a new identity of its SKU. One light at
  a time.
- `POST /api/reset` takes `wifi`, which deletes the saved network.
- `router_with_ble()`: the router, with the setup routes on a `ble`
  transport that the caller gives.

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
