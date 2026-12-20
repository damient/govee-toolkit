# Changelog

Changes to `govee-toolkit-dmx`, the crate that builds the `govee-dmx` binary
from `packages/rust/crates/dmx`. It versions apart from `govee-toolkit` and
releases under `dmx-vX.Y.Z`. The policy is
[`../../../../docs/versioning.md`](../../../../docs/versioning.md). The design
is [`../../../../docs/dmx.md`](../../../../docs/dmx.md).

## [1.7.0] — 2026-12-20

### Changed

- `govee-dmx profile <SKU>` lists no personality wider than 512 channels.
  Asked for by name, it fails with the width.

## [1.6.0] — 2026-12-08

### Changed

- `govee-dmx profile` reads the catalog in use: the catalog release that
  `govee catalog update` installs, when it is newer than the embedded catalog.

## [1.5.1] — 2026-12-07

### Changed

- A look that sends several commands to one device over `lan` waits 50 ms
  between them, up from 5 ms.

## [1.5.0] — 2026-11-23

### Added

- `govee-dmx profile --json` gives each band of a channel a `kind`, such as
  `idle`, `off` or `color`, beside its English `label`.

### Changed

- `govee-dmx` reads its files in the folders of each OS. On macOS and Windows,
  it reads the old folder until you [move it](../../CHANGELOG.md).

### Deprecated

- `~/.config/govee-toolkit` on macOS and Windows
  ([list](../../../../docs/deprecations.md)). While it is read or ignored,
  `govee-dmx` warns on stderr, or in a `deprecated` record with `--json`.

### Fixed

- `input::socket::Listener::bind` shares a fixed port only. On Linux, two
  listeners on port 0 could take each other's frames.

## [1.4.0] — 2026-11-21

### Changed

- The version moves to 1.x: a breaking change now raises the major number.
  See [`docs/versioning.md`](../../../../docs/versioning.md).
