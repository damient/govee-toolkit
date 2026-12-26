# Features

Everything the toolkit does.

## Core

| Feature |
| ------- |
| **Device database** (`devices/*.yaml`): schema and per-SKU definitions, the single source of truth every SDK reads |
| **Protocol documentation** (`docs/protocol/`): `lan`, `ble` and `cloud`, with the undocumented findings |
| **Catalog updates** (`govee catalog update`): a signed catalog release adds devices to every installed package, with no package release. See [`catalog-updates.md`](catalog-updates.md) |
| **Official LAN-capable device list** mirrored offline ([`lan-supported-devices.md`](lan-supported-devices.md)) |
| **Protocol core** (`packages/rust/src/codec`): device files and arguments in, exact bytes out. Raw segment frames included. It does no I/O |
| **Runtime configuration**: enabled modes per device, in YAML, see [`modes.md`](modes.md) |
| **Conformance vectors** (`tests/fixtures/golden/`): the contract every implementation must match, so a port cannot drift unnoticed |
| **`lan` mode, low latency**: reused UDP socket, fire-and-verify, no cloud round-trip |
| **Per-device throttle on `cloud`**: one request per device per interval, and an explicit failure rather than an invisible queue |
| **Discovery**: multicast scan at startup, periodic background refresh, persistent on-disk cache |
| **Undocumented LAN commands**: the raw segment channel is documented and verified on one device. Each further command needs the same treatment once somebody finds it |
| **Segment streaming** (`packages/rust/src/stream`): frames over the raw segment channel of `lan`, at the rate measured on the unit |
| **`ptReal` over LAN**: `ble` frames inside a `lan` command, declared in the device file. Paints the zones of the `ble` mask, and every LED through a stored drawing, without the raw segment channel. Verified on two devices. See [`protocol/lan.md`](protocol/lan.md) 2.9 |
| **Drawings stored on the device** (`draw()`): cells grouped by color, a background and a motion, over `ble` and over `lan` in `ptReal`. The device plays it after the sender stops. A grid and a strip, verified on one device each. See [`protocol/ble.md`](protocol/ble.md) 6.3 and 6.4 |
| **Scenes** (`scene()`): plays a scene of the model's scene library, by name or by code, over `ble` and over `lan` in `ptReal`. `govee scenes fetch` stores the library once, with no account, and a send reads it from the cache. Verified on two devices, and the stored scenes on a third. See [`protocol/ble.md`](protocol/ble.md) 6.5 |
| **Per-device mode selection**: one mode for strict behavior, several for switching, see [`modes.md`](modes.md) |
| **Per-device, per-mode circuit breaker**: `OK` / `DEGRADED` / `DOWN`. The breaker decides from state it already holds, not from a fresh timeout per call |
| **Explicit failures**: a command a mode cannot serve fails and says so. The SDK never approximates one in silence |
| **White temperature** (`color_temp()`): one call sets the kelvin value and, where the frame carries it, the RGB rendering the firmware does not compute |
| **Music** (`music()`): plays an effect the device renders from its own microphone, over `ble`, over `cloud`, and over `lan` in `ptReal`. Verified on two devices. See [`protocol/lan.md`](protocol/lan.md) 2.4 |
| **Music effects with controls** (`music_with()`): plays an effect with the controls of the phone controller (a color list, a direction, a number of keys and others), through the chunked transfer that `devices/music/` describes per effect. Over `ble` the transfer rendered on one device. See [`protocol/ble.md`](protocol/ble.md) 6.2 |
| **Identify** (`identify()`): powers one device on and paints one color, so a person maps an identity to a fixture in the room. `govee identify` and `govee-dmx identify` walk a whole rig, or the devices a target names: an identity, a SKU, a name, a group, and on the bridge a universe and a channel. |
| **Names and groups**: `name:` and `groups:` in `config.yaml` give targets in place of an identity. `Govee::device()` gives the handle of one device, and `Govee::devices()` the handle of any number: every device, a SKU, a group or a list of targets. A verb on it goes to every member at once, and a member that fails stops no other one (`govee on <group>`). `Devices::apply()` sends several verbs in one fixed order, power on first and power off last. |
| **Wi-Fi provisioning** (`provision_wifi()`): puts a device out of the box on a network over `ble`, which is what makes `lan` reachable |

## Modes

| Feature |
| ------- |
| **`lan`**: the undocumented UDP protocol on the local network. Reaches a device on the same network, with no cloud round-trip |
| **`ble`**: GATT over Bluetooth Low Energy, behind the `ble` cargo feature. Reaches a device off the network, within radio range |
| **`cloud`**: the documented HTTPS API, behind the `cloud` cargo feature. Reaches any device the account owns |

## SDKs

One core, in Rust. The other packages bind to it. See [`architecture.md`](architecture.md).

| Feature |
| ------- |
| **Rust** (`packages/rust`): the reference implementation and the only place protocol logic lives |
| **Python** (`packages/python`): PyO3 binding, an `asyncio` API, `abi3` wheels for Linux, macOS and Windows on `x86_64` and `aarch64`, and Linux wheels for `armv7` and for musl |
| **Node.js / TypeScript** (`packages/node`): napi-rs binding, a promise-based API and TypeScript types. Prebuilt addons for Linux and Windows on `x86_64` and `aarch64` and for macOS on `aarch64` |
| Each package versioned and released independently (`rust-vX.Y.Z`, `cli-vX.Y.Z`, `dmx-vX.Y.Z`, `server-vX.Y.Z`, `python-vX.Y.Z`, `node-vX.Y.Z`, `mcp-vX.Y.Z`, `desktop-vYY.M.N`) |

## Tools & apps

| Feature |
| ------- |
| **Studio**, the app (`govee-server`, `apps/studio`, `apps/desktop`): a local Rust server and a web UI. Finds the lights with a `lan` scan, names them and sorts them in rooms, and sets power, brightness, color, white temperature and zones. The Library keeps the presets, the scenes, the music tracks and the effects, and plays a scene or a track. A grid of pads plays scenes, tracks and actions. Stage places the lights of a room in 3D, traces the path of a strip from a photo, and plays a scene on a timeline, in sync with a music track or for a duration, over `lan` (see [`stage.md`](stage.md)). Autopilot runs a program on each room, by hand or on a schedule: a base scene, random scenes and timed scenes. A room with an audio output of its own plays its show at the same time as the others. A change by hand or by remote access takes the lights that it changes, and the program drives the others (see [`autopilot.md`](autopilot.md)). Live (DreamView in the API) streams the colors of a display, mapped on a grid or on the 3D layout of a room, or a music effect that follows the sound of an output or a microphone of this computer, light by light or across the 3D layout of a room, to the zones of the lights over `lan` (see [`dreamview.md`](dreamview.md)). Settings keep the theme and the language, set the access code, export and import a backup, reset, and check for a new release. The Mobile page shares Studio with a phone on the network, and an access code of 6 digits protects it there (see [`server.md`](server.md#access-code)). Remote access lets a web page outside the LAN run the actions that Studio lists, through a relay (see [`remote.md`](remote.md)). Every open Studio shows the changes that another one sends. The desktop app (Tauri) shows Studio in a window on Windows and macOS, with its server in process. On macOS, its menu bar icon opens a panel with power, brightness and color for every light. On Linux, `govee-server` serves Studio to a browser |
| **Device simulator** (`packages/rust/crates/sim`): a fake `lan` device on UDP and a fake `ble` peripheral on GATT, both with fault injection, so tests run without hardware or an adapter |
| **DMX bridge** (`packages/rust/crates/dmx`): the `govee-dmx` node receives DMX on the network and drives devices and segments over `lan`. Art-Net carries the DMX in. See [`dmx.md`](dmx.md) |

## Integrations

| Feature |
| ------- |
| **MCP server** (`integrations/mcp`): a local server over stdio. It describes the catalog, the DMX channel tables, the API of each language and the docs, and drives the devices over `lan`, `ble` and `cloud` through the Node binding. See [`../integrations/mcp/README.md`](../integrations/mcp/README.md) |
| **Stream Deck plugin** (`integrations/streamdeck`): keys that control the lights through Studio. It turns the lights of the home or of a room on or off, gives them a color or a white, moves the brightness, plays a basic or Stage scene, plays, pauses or stops the player, and starts or stops DreamView and Autopilot. See [`../integrations/streamdeck/README.md`](../integrations/streamdeck/README.md) |
