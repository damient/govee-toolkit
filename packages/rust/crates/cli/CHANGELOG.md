# Changelog

Changes to `govee-toolkit-cli`, the crate that publishes the `govee` binary to
crates.io from `packages/rust/crates/cli`. It versions apart from
`govee-toolkit` and releases under `cli-vX.Y.Z`. The policy is
[`../../../../docs/versioning.md`](../../../../docs/versioning.md).

## [1.14.0] — 2026-11-28

### Added

- `govee scenes fetch <SKU>` caches a model's scene library, with no account,
  and `govee scenes list <SKU>` prints it.
- `govee scene <device> <scene>` plays a scene of that library by name or code.
- `govee send` and `govee status` take a set of devices, as the verbs do.
  Each device answers on its own line, and a failure goes to stderr.

### Changed

- **Breaking:** `govee stream` opens on `lan` alone. Another mode fails with
  `no_segment_command`.
- **Breaking:** `govee segment` paints by mask. A native resolution fails
  with `native_zones_unreachable`: use `govee stream`.
- `govee segment` (15 zones) and `govee gradient` reach `lan` on the H6022 and
  the H61A0.

## [1.13.0] — 2026-11-23

### Changed

- `govee` reads its files in the folders of each OS. On macOS and Windows, it
  reads the old folder until you [move it](../../CHANGELOG.md).

### Deprecated

- `~/.config/govee-toolkit` on macOS and Windows
  ([list](../../../../docs/deprecations.md)). While it is read or ignored,
  `govee` warns on stderr, or in a `deprecated` record with `--json`.

## [1.12.0] — 2026-11-21

### Changed

- The version moves to 1.x: a breaking change now raises the major number.
  See [`docs/versioning.md`](../../../../docs/versioning.md).
- `govee scan` that hears nothing warns on stderr what keeps each mode from
  its devices, such as a reply port that another process holds.
