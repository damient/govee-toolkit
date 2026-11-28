# Changelog

Changes to the desktop app in `apps/desktop`. It releases under
`desktop-vX.Y.Z`. The policy is
[`../../docs/versioning.md`](../../docs/versioning.md).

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
