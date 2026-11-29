# Changelog

Changes to the desktop app in `apps/desktop`. It releases under
`desktop-vX.Y.Z`. The policy is
[`../../docs/versioning.md`](../../docs/versioning.md).

## [Unreleased]

### Added

- On macOS, an icon in the menu bar opens a panel that turns every light
  on or off and sets the brightness. It has the rounded corners of a menu
  of macOS and no outline. A right click opens Studio or quits.
- On macOS, a close hides the window, and the app stays in the menu bar.
  A click on the Dock icon shows the window again.
- On macOS, the welcome of Studio opens the Local Network page of System
  Settings.
- The menu bar icon and its panel come when Studio is past its welcome, so
  the first launch asks for the local network from the welcome, not before.

### Fixed

- The `.dmg` window shows the app and the Applications folder on a
  background with an arrow, to drag the app in. dmgbuild writes the
  layout, which the Finder script of the bundler left empty.
- The app icon has the size of the other icons on macOS 26 and later. The
  bundle carries an Icon Composer icon, which macOS draws on its own grid.
- The menu bar icon fits in a square, as the icons of the system do.
- A local build with no signing identity signs the whole bundle ad hoc,
  with the bundle identifier, as the release workflow does.

## [0.1.0] — 2026-11-28

### Added

- Carries Studio 0.2.0: see [`../studio/CHANGELOG.md`](../studio/CHANGELOG.md).
- Studio in a window on macOS and Windows. The app runs the Studio server
  in its own process on the loopback port 4090.
- The release carries a `.dmg` for macOS on Apple silicon and a
  `-setup.exe` for Windows. `desktop-latest` carries them with no version.
- The app checks once a day for a new `desktop-v` release. Home shows it,
  and on macOS the app menu has Check for Updates.
- A link that opens a new window opens in the system browser.
- Studio takes the language of the system until the user picks one in
  Settings.
