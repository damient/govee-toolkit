# Changelog

Changes to `govee-toolkit`, the crate published to crates.io from
`packages/rust`. `govee-toolkit-sim` and `xtask` are
workspace crates with `publish = false`, and the same entries cover them.
`govee-toolkit-cli` releases apart, and keeps its own changelog:
[cli](crates/cli/CHANGELOG.md). The policy is
[`../../docs/versioning.md`](../../docs/versioning.md).

## [Unreleased]

### Fixed

- `lan`: the status request that verifies a command goes out 400 ms after the
  last command to the device. It went out between two commands, and a device
  that drops the third datagram in a row lost the color of a change that set
  the brightness and the color.
- `lan`: a segment stream that opens cancels the verification that waits. An
  armed device answers no status, and the breaker counted that silence.

## [1.25.0] — 2026-12-26

### Added

- `transport::Error::Released`, code `released`: a `lan` status request or
  scan that `Govee::close` interrupts fails with it at once.
- `ble::wire::Peripheral::disconnect` closes a link. The default does nothing.

### Fixed

- `Error::is_offline` is true for a `ble` device that goes silent while its
  link opens. The code stays `io`.
- A `ble` link that fails to open, or that a write fails on, is closed, so the
  next command starts on a new link.
- `Govee::close` disconnects each `ble` device, so another controller can
  connect to it. A command that arrives during the close waits for it.

## [1.24.0] — 2026-12-20

### Added

- A model row of a `devices/listed/` file takes `length_m`. The model gets it
  as `Device::geometry`, a `Geometry::Line`.
- `Geometry::Chain { units, spacing_m }`: separate lights on one cable, read
  from `units` and `spacing_m` of `geometry:`.
- `Measurements::frame_gap_ms`: where a file records it, a paint of several
  colors sends each frame in its own command, that many ms apart.
- `Transport::acknowledges`: whether a successful send tells that the device
  got the command. It is `false` for `lan`, and `true` by default.

### Changed

- An installed catalog release drops an unknown key of `geometry:` or of a
  listing row, and keeps the file
  ([`docs/catalog-updates.md`](../../docs/catalog-updates.md)).
- `profile::served` leaves out a personality wider than one universe.
  `Profile::of` still returns `Error::TooWide` for it.

### Fixed

- `DeviceHandle::identify`, and so the identify walk, fails with
  `Unreachable` when a `lan` device does not answer a status request.
- The identify walk skips its closing hold when no device took the pass.
- A `ble` command to a device that does not advertise after the rescan fails
  with `Unreachable`, code `unreachable`. It failed with `Io`.

## [1.23.0] — 2026-12-15

### Added

- A file of `devices/listed/` with `adds: draw` gives listed models a
  `role: draw` family, with the cell count, grid and defaults of each model.
- `codec::Error::ListedDraw` (code `listed_draw`): a row of that file does
  not apply.
- `transport::Error::PortForbidden` (code `port_forbidden`): the system refuses
  the `lan` reply port, as in a port range that Windows reserves.
- `transport::Error::NoRadio` (code `no_radio`): `ble` finds no Bluetooth
  adapter or service (a stopped `bluetoothd`), or the radio is off at a scan.

### Fixed

- `Error::is_offline` is true for a `ble` connection that fails, and for a
  `lan` send with no route to the network ("Network is unreachable").

## [1.22.0] — 2026-12-13

### Added

- `Measurements::disarm_settle_ms` and `Measurements::disarm_settle`: how
  long a unit needs after the disarming frame, 50 ms by default.
- `Measurements::reactive_zones`: the zone count at which the unit follows a
  live source with no visible lag. Validation refuses 0.

### Fixed

- `Devices::apply` sends at once to the members that a transport heard from.
  A member that waits for a scan holds back no other member.
- `DeviceHandle::status` sends no request to a device with an armed segment
  channel, and returns the last status heard.
- `lan`: a send to a device that left the network keeps the socket open for
  the requests to the other devices.
- `Error::is_offline` is `true` for "No route to host" and "Host is down".
  `lan` counts such a send as a request with no answer.
- `SegmentStream::close` waits `disarm_settle` after the disarm, so that the
  next command reaches the unit.

## [1.21.0] — 2026-12-08

### Added

- `installed`: the catalog that a program starts with: a newer signed bundle
  in the cache folder ([`docs/catalog-updates.md`](../../docs/catalog-updates.md)).
- `installed::update` and `installed::fetch`, behind the new `catalog-update`
  feature: download and install the latest catalog release.
- `requires:` in a catalog file: the earliest `govee-toolkit` that reads it.
  An earlier build keeps its own copy, listed in `Installed::held`.
- `codec::CATALOG_VERSION`, `codec::Requires`, `paths::catalog_dir`, and
  `Error::CatalogBundle` with the code `catalog_bundle`.

### Changed

- A catalog file with a key that the schema does not name fails to load.
  Check the files of `catalog.local_devices` for a stray key.
- Each `Govee` keeps the music effects of the catalog that it started with.

### Fixed

- The crate builds with `ble` alone or `cloud` alone, with no warning.
- `ble`: on an encoded link, a host colour frame goes out in the clear and a
  short reply is not decoded ([`docs/protocol/ble.md`](../../docs/protocol/ble.md)).

## [1.20.0] — 2026-12-07

### Added

- `scene_hue()` on `DeviceHandle` and `Devices`, and `Verb::SceneHue`: play
  a scene in one of its 12 color choices (`scene_tones()`, `Tone`).
- `music_with()` on `DeviceHandle` and `Devices`, with `MusicControls` and
  `Verb::MusicWith`: play a music effect with its controls.
- `codec::music` reads `devices/music/`: the effect names by language, the
  effect list of each model and the controls.
- `codec::Error::MusicParam` and `codec::Error::MusicTable`.
- `Supported::music`, `music_transfer`, `scene`, `scene_builtin` and
  `plays`: what a device accepts on a mode.
- `scenes::fetched_at`, and the scene icons: `icon_url`, `cached_icon`,
  `fetch_icon` and `image_type`.
- `DeviceHandle::join_wifi()` puts a device on Wi-Fi over `ble`, waits for
  the join, then turns LAN Control on.
- `DeviceHandle::wifi_mac()` and `lan_control_on()` read the Wi-Fi MAC and
  the state of LAN Control.
- `Govee::endpoints()`, `ble::Transport::advertised()` and
  `Transport::read_within()`.
- `category` on `ListedModel`, `Device` and `Catalog`: the category that a
  listing gives a model, for example `LED Bulbs`.
- `DeviceHandle::command_gap()` and `Measurements::command_gap_ms`: the wait
  between two commands, per device file and mode.
- `Command::notice()` and `Encoded::notice`: a report that the device sends
  unasked. A read of such a command waits for it and writes nothing.
- Device files take new roles, hue frame fields, `${name:tail}`, and several
  `role: scene` entries. See `devices/schema.yaml`.

### Fixed

- `color()` fills a `role: zones` argument with every zone. A `color` entry
  with a zone mask failed.
- `Devices::apply` waits the command gap between two verbs, and
  `lan::COMMAND_GAP` is 50 ms. A device dropped a command in silence.
- `ble`: a chunked transfer that reads an acknowledgement waits 300 ms
  between two frames.
- `provision_wifi()` returns the result of the transfer when the release of
  the Wi-Fi module fails.
- `lan`: a burst of scans shares one scan, and `status` asks twice before it
  fails after 1 s.

## [1.19.1] — 2026-11-29

### Fixed

- `lan`: a request that fails with "No route to host" or "Network is
  unreachable" closes the socket. The next one binds a new one.

## [1.19.0] — 2026-11-28

### Added

- `DeviceHandle::scene()` plays a `Scene`, and `scene_named()` plays one by
  name or code from the cache. `Devices::scene()`, `Verb::Scene`.
- `scenes::fetch()` stores the scene library of a model in the cache folder,
  with no account. `scenes::load()` and `scenes::find()` read it back.
- `DeviceHandle::draw()` stores a `Drawing` of the LEDs, which the device
  keeps. `Supported::draw` and `Supported::grid` give its LEDs and cells.
- `Verb::repaints()`: `true` for a verb that repaints every LED, which
  replaces a drawing.
- `Error::is_offline()`: the device does not answer now. `Error::Scenes`
  carries the scene errors.
- `codec::encode_batch()` encodes several commands, and puts consecutive
  commands that share an envelope in one envelope.
- Device files take `${frames}`, `${name:16le}`, length spans, zone groups,
  an integer `default`, and the scene and drawing roles: `devices/schema.yaml`.

### Changed

- A minor release can add an enum variant or a struct field: write a `_` arm.
  See [`docs/versioning.md`](../../docs/versioning.md#what-a-minor-release-can-add).
- **Breaking:** `DeviceHandle::segment()` takes `role: segment_color_masked`
  alone. `Resolution::Native` fails: use `draw()` or `open_stream()`.
- **Breaking:** `DeviceHandle::open_stream()` takes `role: segment_color`
  alone: `ble` and `cloud` fail with `no_segment_command`. Use `segment()`.
- `segment()` and `gradient()` reach `lan` on the H6022 and the H61A0, in one
  `ptReal` datagram. `segment()` paints the 15 groups of the mask.

### Deprecated

- `Segments::armed` is always `false`: `segment()` arms no channel on any
  mode. Read `Supported::segments` alone.

### Fixed

- `segment()` sends no arming frame and no settle wait before a masked paint.
- A `lan` scan reply counts as an answer: the next command to that device
  goes out with no `Degraded` or `Down` cooldown.

## [1.18.0] — 2026-11-23

### Added

- `paths::credentials_file()` names `credentials.env` in the configuration
  folder. `Env::load()` reads it last, for the names that nothing else sets.
- `Env::from_file_alone()` reads one `.env` file without the process
  environment. `Env::file_text()` writes variables in that format.
- `config::edit_devices()` applies a list of `config::DeviceEdit` to a
  configuration file. The other keys stay, the comments do not.
- `Supported::of()` reads what the role verbs accept on one mode, from the
  device file.
- `Govee::reconfigure()` gives a running `Govee` a new configuration. A change
  to `catalog`, `lan`, `cloud` or the API key gives `Error::Configuration`.
- `profile::report::json()` gives each band of a channel a `kind`, such as
  `idle`, `off` or `color`.

### Changed

- The configuration and cache folders follow the convention of each operating
  system (`paths::config_dir()`, `paths::cache_dir()`):
  - macOS: `~/Library/Application Support/govee-toolkit` and
    `~/Library/Caches/govee-toolkit`. No `XDG_*` variable applies.
  - Linux: `$XDG_CONFIG_HOME/govee-toolkit` and `$XDG_CACHE_HOME/govee-toolkit`.
  - Windows: `%APPDATA%\govee-toolkit` and `%LOCALAPPDATA%\govee-toolkit`.

  On macOS and Windows, move `~/.config/govee-toolkit` to the new folder. It
  is read only while the new folder does not exist. The old cache can go.

### Deprecated

- On macOS and Windows, the configuration folder `~/.config/govee-toolkit`.
  `paths::legacy_warning()` gives the warning line
  ([`docs/deprecations.md`](../../docs/deprecations.md)).

### Fixed

- On Linux, two `lan::Transport` on port 0 could share a port and its
  replies.

## [1.17.0] — 2026-11-21

### Added

- `Govee::transport_problems()` and `Transport::problems()` report what keeps
  a transport from its devices on this host.

### Changed

- The version moves to 1.x: a breaking change now raises the major number.
  See [`docs/versioning.md`](../../docs/versioning.md).
- **Breaking:** `Measurements` carries `status_settle_ms`. A struct literal
  takes `..Measurements::default()`.
- **Breaking:** `Govee::shutdown()` is `Govee::close()`. Rename each call.
  It frees the `lan` reply port before it returns.
- **Breaking:** `LanConfig::cache_path()` is
  `LanConfig::device_cache_file()`. Rename each call.
- `DeviceHandle::status()` waits `Measurements::status_settle()` after a
  command from the same process, so it reports the new state.
- `Govee::problems()` reports a `lan` reply port that another socket holds.
