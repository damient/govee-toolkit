# Changelog

Changes to `govee-toolkit` (Python), the binding over the Rust core in
[`../rust`](../rust). The policy is
[`../../docs/versioning.md`](../../docs/versioning.md).

## [1.13.1] — 2026-12-27

### Changed

- The binding builds on `govee-toolkit` 1.25.1. A `lan` status request or scan
  that `Govee.close()` interrupts fails at once with the code `released`.

### Fixed

- Over `lan`, the status request that verifies a change goes out after its last
  command. Some devices lost the last value, such as the color.
- A `ble` link that fails to open or to write is closed, and `Govee.close()`
  disconnects each `ble` device, so another controller can connect to it.

## [1.13.0] — 2026-12-20

### Added

- The binding builds on `govee-toolkit` 1.24.0. It loads the catalog files
  that require 1.23 or 1.24: the flood lights, the `H70C4` family, the white
  range of the listed models. See [`CHANGELOG.md`](../../CHANGELOG.md#catalog).

### Fixed

- `DeviceHandle.identify()` over `lan`, and a `ble` command to a device that
  does not advertise, fail with `TransportError`, code `unreachable`.

## [1.12.0] — 2026-12-08

### Added

- `catalog_status()`, `update_catalog()` and `reset_catalog()`:
  the catalog in use, an update from the latest signed catalog release,
  and a reset to the catalog of the build. See
  [`docs/catalog-updates.md`](../../docs/catalog-updates.md).
- `Catalog.installed()`: the catalog in use, the downloaded one when it is
  newer than the build.

## [1.11.1] — 2026-12-07

### Changed

- **Breaking:** `DeviceHandle.send()` takes `scene_rgb` or `scene_rgbic` in
  place of `scene` on the H6008, H61A0 and H6022. `scene()` is unchanged.
- The binding builds on `govee-toolkit` 1.20.0.

### Fixed

- Over `lan`, `Devices.apply()` waits 50 ms between two commands to one device,
  and `DeviceHandle.status()` asks twice before it fails.

## [1.11.0] — 2026-11-28

### Added

- `fetch_scenes(sku)` stores the scene library of a model in the cache, and
  `load_scenes(sku)` reads it back as a list of `Scene`.
- `DeviceHandle.scene()`, `Devices.scene()` and `apply(scene=...)` play a scene
  by name or by code. An unknown or ambiguous name raises `CodecError`.
- `DeviceHandle.draw()` stores a drawing of the LEDs, and the device keeps
  playing it.

### Changed

- **Breaking:** `DeviceHandle.open_stream()` opens on `lan` alone. Another mode
  fails with `no_segment_command`. Paint `ble` and `cloud` with `segment()`.
- **Breaking:** `segment()` paints by mask. A native resolution fails with
  `native_zones_unreachable`: stream instead.
- `segment()` over `lan` paints the 15 mask groups of the H6022 and the H61A0,
  and the colors stay.

## [1.10.0] — 2026-11-23

### Changed

- The binding reads its files in the folders of each OS. On macOS and Windows,
  it reads the old folder until you [move it](../rust/CHANGELOG.md).

### Deprecated

- `~/.config/govee-toolkit` on macOS and Windows: the binding issues a
  `FutureWarning` at import ([list](../../docs/deprecations.md)).

## [1.9.0] — 2026-11-21

### Added

- `Govee.transport_problems()` gives what keeps the transports of the modes
  named from their devices, such as a reply port that another socket holds.

### Changed

- The version moves to 1.x: a breaking change now raises the major number.
  See [`docs/versioning.md`](../../docs/versioning.md).
- `Govee.close()` frees the `lan` reply port. The next call opens the
  transports again.
- `DeviceHandle.status()` right after a command waits until the device reports
  the new state.
- `Govee.problems()` reports a `lan` reply port that another socket holds.
