# Changelog

Changes to the desktop app in `apps/desktop`. It releases under
`desktop-vX.Y.Z`. The policy is
[`../../docs/versioning.md`](../../docs/versioning.md).

### Added

- Studio checks for a new release of the app once a day, from the
  `desktop-v` tags of the repository. Home shows it, and the download
  button gets the file for the system. On macOS, the app menu has
  Check for Updates.
- A link that opens a new window opens in the system browser.
- On macOS in `tauri dev`, About, Hide and Quit show the name of the app.
- Studio in a window on macOS and Windows. The app runs the Studio server
  in its own process on the loopback port 4090.
- The release carries a `.dmg` for macOS on Apple silicon, and a
  `-setup.exe` for Windows. The release `desktop-latest` carries the same
  files under names without a version.
- Studio speaks English, French, German, Spanish and Italian. Until the
  user picks a language in Settings, the app takes the language of the
  system.
