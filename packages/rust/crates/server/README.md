![Govee Toolkit](https://raw.githubusercontent.com/damient/govee-toolkit/main/docs/assets/banner.png)

# Govee Toolkit Server

Studio in your browser. `govee-server` finds the lights on your network, puts
them in rooms and sets them from your own computer. Open it on a phone or a
tablet of the same Wi-Fi, too. It is the server that the desktop app of Studio
runs inside, for Linux, for a Raspberry Pi, or for any machine that stays on.

[![status](https://img.shields.io/badge/status-stable-green)](https://github.com/damient/govee-toolkit/blob/main/docs/features.md)
[![license](https://img.shields.io/badge/license-MIT-blue)](https://github.com/damient/govee-toolkit/blob/main/LICENSE)
[![ci](https://github.com/damient/govee-toolkit/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/damient/govee-toolkit/actions/workflows/ci.yml?query=branch%3Amain)

[![govee-toolkit on crates.io](https://img.shields.io/crates/v/govee-toolkit?logo=rust&logoColor=white&label=govee-toolkit)](https://crates.io/crates/govee-toolkit)
[![govee-toolkit-cli on crates.io](https://img.shields.io/crates/v/govee-toolkit-cli?logo=rust&logoColor=white&label=govee-toolkit-cli)](https://crates.io/crates/govee-toolkit-cli)
[![govee-toolkit-dmx on crates.io](https://img.shields.io/crates/v/govee-toolkit-dmx?logo=rust&logoColor=white&label=govee-toolkit-dmx)](https://crates.io/crates/govee-toolkit-dmx)
[![govee-toolkit-server on crates.io](https://img.shields.io/crates/v/govee-toolkit-server?logo=rust&logoColor=white&label=govee-toolkit-server)](https://crates.io/crates/govee-toolkit-server)
[![govee-toolkit on PyPI](https://img.shields.io/pypi/v/govee-toolkit?logo=python&logoColor=white&label=govee-toolkit)](https://pypi.org/project/govee-toolkit/)
[![govee-toolkit on npm](https://img.shields.io/npm/v/govee-toolkit?logo=npm&logoColor=white&label=govee-toolkit)](https://www.npmjs.com/package/govee-toolkit)

## What it does

- Switch your lights on and off, pick a color, set the brightness: one light,
  a room or the whole home.
- Play the scenes built into each light, let it move with the music, or paint
  it LED by LED.
- Keep your scenes, music tracks and saved colors in one library.
- Fire scenes and actions from a grid of pads, for a party or a show.
- Build light shows on a timeline, in time with the music, and watch the room
  light up in 3D.
- Put a new light on your Wi-Fi over Bluetooth.

Studio drives the lights over your Wi-Fi (`lan`), from your own machine.

<br>

<p align="center">
  <a href="https://gvetk.com/studio/"><img alt="Studio" src="https://img.shields.io/badge/Studio-0b7285?style=for-the-badge"></a>
  <a href="https://gvetk.com/docs/start/"><img alt="Get started" src="https://img.shields.io/badge/Get%20started-3b444b?style=for-the-badge"></a>
  <a href="https://gvetk.com/devices/"><img alt="Devices" src="https://img.shields.io/badge/Devices-3b444b?style=for-the-badge"></a>
  <a href="https://github.com/damient/govee-toolkit/blob/main/docs/server.md"><img alt="Server reference" src="https://img.shields.io/badge/Server%20reference-3b444b?style=for-the-badge"></a>
</p>

## Install

On Windows and macOS, the desktop app is the simple way: download it from
[gvetk.com/studio](https://gvetk.com/studio/). On any platform, install the
server with cargo:

```sh
cargo install govee-toolkit-server
govee-server
```

Then open <http://127.0.0.1:4080>. On Linux, the `ble` mode needs
`libdbus-1-dev` to build.

To use Studio on a phone or a tablet, open the Mobile page of Studio on this
computer and switch sharing on. Studio then shows a code to scan.

## Linux

On Linux, `govee-server` serves Studio to a browser on this machine, or to a
phone or a tablet on the network.
[`systemd/govee-server.service`](https://github.com/damient/govee-toolkit/blob/main/packages/rust/crates/server/systemd/govee-server.service)
starts the server at boot and restarts it after a failure:

```sh
cargo install govee-toolkit-server
cp systemd/govee-server.service ~/.config/systemd/user/
systemctl --user enable --now govee-server
sudo loginctl enable-linger "$USER"
```

Read the output with `journalctl --user -u govee-server`.

On a machine with no screen, such as a Raspberry Pi, switch sharing on in the
file: put a `#` before the first `ExecStart` line, and remove the `#` before
the second. Then open `http://<address of the machine>:4080` on a phone or a
computer of the network.

**The server has no password.** When sharing is on, any device on your
network can control the lights.

## Contributing

The protocol is implemented once, in Rust. The server holds no protocol logic:
it calls the same core as the CLI and the bindings.
[`docs/server.md`](https://github.com/damient/govee-toolkit/blob/main/docs/server.md)
gives the routes of the API, the files that the server keeps and how to run it
from the repository.
[`docs/stage.md`](https://github.com/damient/govee-toolkit/blob/main/docs/stage.md)
describes the scenes and the effects of Stage.

Confirming whether your model works needs no code:
[`devices/README.md`](https://github.com/damient/govee-toolkit/blob/main/devices/README.md) walks through it.

## Legal notice

The "Govee" trademark is used descriptively only, to identify compatible
devices. This project is not affiliated with, sponsored by, or endorsed by
Govee.

## License

[MIT](https://github.com/damient/govee-toolkit/blob/main/LICENSE)

<!-- Absolute: this file is the package description on the registry, where a
     relative link out of the package directory is dead. -->
