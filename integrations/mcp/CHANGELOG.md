# Changelog

Changes to `govee-toolkit-mcp`, the MCP server in `integrations/mcp`. It
versions apart from the binding it wraps and releases under `mcp-vX.Y.Z`. The
policy is [`../../docs/versioning.md`](../../docs/versioning.md).

## [1.6.0] — 2026-12-27

### Changed

- The version moves to 1.x: a breaking change now raises the major number. See
  [`docs/versioning.md`](../../docs/versioning.md#semver).
- The server wraps the Node binding `govee-toolkit` 1.12.1.

### Fixed

- Over `lan`, `set` and `send` keep the last value of a change. Some devices
  lost it, such as the color.
- A `ble` link that fails to open or to write is closed, so another controller
  can connect to the device.

## [0.5.1] — 2026-12-20

### Changed

- The server wraps the Node binding `govee-toolkit` 1.12.0. It reads the
  flood lights, the `H70C4` family and the white range of the listed models.

### Fixed

- `identify` fails when a `lan` light does not answer.

## [0.5.0] — 2026-12-09

### Added

- `catalog_status` and `update_catalog`: the catalog version in use, and an
  update from the latest signed catalog release.

### Changed

- The catalog tools read the catalog in use, the downloaded one when it is
  newer than the build.
- The server wraps the Node binding `govee-toolkit` 1.11.0.

## [0.4.1] — 2026-12-07

### Changed

- **Breaking:** `send` takes `scene_rgb` or `scene_rgbic` in place of `scene`
  on the H6008, H61A0 and H6022. `set` with `scene` is unchanged.
- The server wraps the Node binding `govee-toolkit` 1.10.1.

### Fixed

- Over `lan`, `set` waits 50 ms between two commands to one device, and
  `status` asks twice before it fails.

## [0.4.0] — 2026-11-28

### Added

- `set` takes `scene`: a name or a code, played from the scene library of the
  model in the cache. `govee scenes fetch <SKU>` fills the cache.

### Changed

- **Breaking:** `set` paints `segment` by mask, and the colors stay. The
  `native` resolution fails with `native_zones_unreachable`.
- **Breaking:** `stream` opens on `lan` alone. Another mode fails with
  `no_segment_command`.
- The server wraps the Node binding `govee-toolkit` 1.10.0.

## [0.3.1] — 2026-11-23

### Changed

- The server reads its files in the folders of each OS. On macOS and Windows, it
  reads the old folder until you [move it](../../packages/rust/CHANGELOG.md).
- The server wraps the Node binding `govee-toolkit` 1.9.0.

### Deprecated

- `~/.config/govee-toolkit` on macOS and Windows: the server logs a
  `DeprecationWarning` ([list](../../docs/deprecations.md)).

## [0.3.0] — 2026-11-21

### Added

- `stream` plays frames on the segment channel of one or more devices in
  step, for 120 s at most, then disarms. See the [README](README.md#tools).
- `scan` that hears nothing answers `problems`, such as a reply port that
  another process holds.

### Changed

- **Breaking:** call `list_models`, which answers `models`, `describe_model`
  and `gtk://models/{sku}` in place of the `device` names.
- The server frees UDP port 4002 30 s after the last call, so `govee` on the
  same host hears replies. `GOVEE_MCP_IDLE_MS` sets the delay (0 turns it off).
- `status` right after a command waits until the device reports the new state.
- The server wraps the Node binding `govee-toolkit` 1.8.0.
