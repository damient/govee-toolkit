# Desktop app

Studio in a window, on Windows and macOS, built with Tauri 2. On Linux, run
`govee-server` and open Studio in a browser: see
[`govee-toolkit-server`](../../packages/rust/crates/server/README.md#linux).

- The web UI is the build of [`../studio/`](../studio/).
- The server is `govee-toolkit-server`, in the same process. It listens on
  the loopback port 4090, or on a free port when another program holds 4090,
  and serves the web UI. The window opens the address of the server.
- The server reads and writes the files of the configuration folder, as
  `govee-server` does: see its [README](../../packages/rust/crates/server/README.md#files).
- Export in Settings saves the backup in the Downloads folder. A name that
  exists gets a number.
- A release build serves the UI that the server crate compiles in. A debug
  build reads `../studio/dist`.
- On macOS, the menu bar icon opens a second window on `/panel` of the
  server. A link to `/open` in that window shows the main window. The icon
  and the window come after `POST /api/welcomed`, which Studio sends when
  it is past its welcome.
- On macOS, a close hides the main window. Quit ends the app.

## Requirements

- Rust and Node 26.
- Windows: the WebView2 runtime, which Windows 11 includes.

## Run

```sh
npm install
npm run dev
```

`dev` builds the web UI once, then opens the window. After a change to
`../studio/src`, run `npm run build` in `../studio` and reload the
window: View > Reload, or Cmd+R on macOS.

`npm run build` makes the installers of the current platform under
`src-tauri/target/release/bundle/`: the `.app` on macOS, the `-setup.exe`
on Windows. See [Disk image](#disk-image) for the `.dmg`.

## Icons

`npm run icons` writes `src-tauri/icons/` from `icon.svg`. Keep the files
that `tauri.conf.json` lists and `icon.png`, and delete the mobile and Store
icons.

`icon.svg` follows the app icon grid of macOS: an 824 px body centered on a
1024 px canvas. Do not use the site favicon, which fills its canvas: the Dock
then shows it larger than the other apps.

macOS 26 and later draws an `.icns` icon smaller, in a frame. The bundle
also carries `src-tauri/icons/icon.icon`, an Icon Composer icon: the dark
fill of `icon.svg` and `Assets/dots.svg` on the full 1024 px canvas. macOS
applies its own mask and grid. Tauri compiles it with `actool`, which needs
Xcode 26 or later. Keep the dots of the two icons equal.

`tray.svg` is the menu bar icon, a template image: macOS paints it in the
color of the menu bar. Write `src-tauri/icons/tray.png` from it with
`rsvg-convert -w 36 -h 36 tray.svg -o src-tauri/icons/tray.png`.

## Disk image

On macOS, `npm run build` makes the `.app` and `npm run dmg` makes the
`.dmg` from it. `dmg` needs [dmgbuild](https://pypi.org/project/dmgbuild/)
(`pip install dmgbuild`). dmgbuild writes the window layout itself, with no
Finder script. `dmg/settings.py` holds the layout.

`dmg/background.svg` is the background of the window. The positions in
`dmg/settings.py` put the icons on its arrow. Finder draws the image from the
top left corner at its own size, so the canvas is larger than the window: a
larger window shows the same color. Write the TIFF, which holds a 1x and a
2x image, with:

```sh
rsvg-convert -w 1600 -h 1200 dmg/background.svg -o bg1.png
rsvg-convert -w 3200 -h 2400 dmg/background.svg -o bg2.png
tiffutil -cathidpicheck bg1.png bg2.png -out bg.tiff
tiffutil -lzw bg.tiff -out dmg/background.tiff
```

Finder on macOS 26 and later shows its tab bar over the window. The layout
cannot hide it.

## Planned

- Auto-discovery on launch
