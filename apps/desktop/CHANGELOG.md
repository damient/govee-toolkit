# Changelog

Changes to the desktop app in `apps/desktop`. It releases under
`desktop-vYY.M.N`. The policy is
[`../../docs/versioning.md`](../../docs/versioning.md).

## [26.12.2] — 2026-12-27

### Added

- Carries Studio 26.12.2: see [`CHANGELOG.md`](../studio/CHANGELOG.md).

## [26.12.1] — 2026-12-26

### Fixed

- Carries Studio 26.12.1: see [`CHANGELOG.md`](../studio/CHANGELOG.md).

## [26.12.0] — 2026-12-20

### Added

- Carries Studio 26.12.0: see [`CHANGELOG.md`](../studio/CHANGELOG.md).

### Changed

- The version number gives the year and the month of the release:
  `26.12.0` follows `0.7.0`. See
  [`versioning.md`](../../docs/versioning.md#calendar-versioning).

## [0.7.0] — 2026-12-15

### Added

- Carries Studio 0.7.0: see [`CHANGELOG.md`](../studio/CHANGELOG.md).

## [0.6.0] — 2026-12-13

### Added

- Carries Studio 0.6.0: see [`CHANGELOG.md`](../studio/CHANGELOG.md).
- The app sends the anonymous statistics of Studio, and keeps their queue on
  disk when it quits: see [`stats.md`](../../docs/stats.md).
- The computer stays awake while an Autopilot program runs. The display can
  sleep.
- On macOS, the app opens the Screen Recording and Microphone pages of System
  Settings, for Live in Studio.
- The screen and audio capture of Live. Screen capture code from
  govee-mirror by Replica-, MIT.
- A `mailto:` link opens the mail app of the system.

## [0.5.0] — 2026-12-08

### Added

- Carries Studio 0.5.0: see [`../studio/CHANGELOG.md`](../studio/CHANGELOG.md).
- On macOS, the window opens the Files & Folders and Bluetooth pages of
  System Settings, for the welcome of Studio.

## [0.4.0] — 2026-12-07

### Added

- Carries Studio 0.4.0: see [`../studio/CHANGELOG.md`](../studio/CHANGELOG.md).
- The window opens at 1280 by 820 points, in the middle of the screen.
- On macOS, the menu bar panel takes the height of its content, up to 640
  points.

## [0.3.0] — 2026-11-29

### Added

- Carries Studio 0.3.0: see [`../studio/CHANGELOG.md`](../studio/CHANGELOG.md).
- On macOS, a menu bar icon opens a panel that turns every light on or off
  and sets the brightness. A right click opens Studio or quits.
- The menu bar icon shows once the welcome of Studio is done.
- On macOS, a close hides the window and the app stays in the menu bar. A
  click on the Dock icon shows the window again.
- On macOS, the welcome of Studio opens the Local Network page of System
  Settings.

### Fixed

- The `.dmg` window shows the app and the Applications folder, with an arrow.
- The app icon has the size of the other icons on macOS 26 and later.

## [0.1.0] — 2026-11-28

### Added

- Carries Studio 0.2.0: see [`../studio/CHANGELOG.md`](../studio/CHANGELOG.md).
- Studio in a window on macOS and Windows, with its own server on the
  loopback port 4090.
- The release carries a `.dmg` for macOS on Apple silicon and a
  `-setup.exe` for Windows. `desktop-latest` carries them with no version.
- The app checks once a day for a new `desktop-v` release. Home shows it,
  and on macOS the app menu has Check for Updates.
- A link that opens a new window opens in the system browser.
- Studio takes the language of the system until the user picks one in
  Settings.
