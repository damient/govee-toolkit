# Changelog

Changes to Studio, the web UI in `apps/studio`. It has no release of its
own: `govee-server` and the desktop app carry it, and their changelogs name
the Studio version that each release carries. Settings shows the version.
The policy is [`../../docs/versioning.md`](../../docs/versioning.md).

## [Unreleased]

### Added

- An error shows a plain sentence with what to do. The technical text of
  the server goes under More details, which turns into Less details when
  it is open. A light that refuses a change says
  so in its own words.
- A failed action shows in a toast at the bottom right, above the tab bar
  on a phone. The toast names the light, and an error stays until you close
  it. A new action on that light closes it. The cards, the light panel,
  Setup, Settings, Mobile and the menu bar panel use it.

## [0.2.0] — 2026-11-28

### Added

- The light panel has a Draw tab. It paints the LEDs on the grid of the
  device, or on a strip folded into rows. Black leaves a LED unlit.
- The light panel saves the Color or Draw tab as a preset. A Presets tab
  applies, edits and deletes the presets of the light.
- Home follows the changes that another Studio makes on the same server:
  lights, rooms and presets. Refresh updates every Studio.
- The bar of Home has refresh, a global brightness in percent and a card
  that opens the setup. On a phone, a dropdown replaces the room tabs.
- On Home, with no light on, the power button turns on every light shown
  that answers.
- A zone preset sends one request with a color per zone.
- Studio checks once a day for a new release of the server or of the
  desktop app, and shows it on Home. Settings > Updates checks at once.
- Settings > Reset can reset the presets.
- Studio speaks French, German, Spanish and Italian. It takes the browser
  language until the user picks one in Settings.

### Fixed

- Studio starts two commands to one light 100 ms apart at least, and sends
  the last value. A fast drag kept the last brightness from applying.
- The power button of the Home bar aligns with the cards.

## [0.1.0] — 2026-11-23

### Added

- Home shows one card per light of `config.yaml`, with its state, power,
  color and brightness. A light panel sets the color, the white, the
  segments and the gradient.
- Setup scans the network, then adds, renames and identifies the lights,
  and puts them in rooms.
- Settings holds the theme, the language, the network sharing, the backup
  and the reset.
