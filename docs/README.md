# Documentation

- [`features.md`](features.md): everything the toolkit does
- [`architecture.md`](architecture.md) — one Rust core, bindings around it, and
  the conformance vectors that hold them together
- [`catalog-updates.md`](catalog-updates.md): the signed catalog release that
  adds devices without a package release
- [`compatibility.md`](compatibility.md) — which devices work, in which modes
- [`lan-supported-devices.md`](lan-supported-devices.md) — Govee's own list of
  models that expose the LAN switch
- [`modes.md`](modes.md) — the `lan` / `ble` / `cloud` mode model and per-device
  selection
- [`dmx.md`](dmx.md) — the DMX bridge: the channel table, the patch and the
  send policy
- [`server.md`](server.md): the Studio server: its routes, its files and
  its errors
- [`autopilot.md`](autopilot.md): Autopilot: the programs of a room, the
  schedules, and what stops a program
- [`remote.md`](remote.md): remote access: the link to a relay, the actions
  and the protocol
- [`stats.md`](stats.md): the anonymous statistics of Studio, and how to
  turn them off
- [`dmx-profiles.md`](dmx-profiles.md) — the DMX channel table of every device
  file, generated
- [`protocol/lan.md`](protocol/lan.md) — LAN protocol: documented part plus
  undocumented commands
- [`protocol/ble.md`](protocol/ble.md) — BLE / GATT notes per SKU family
- [`protocol/cloud.md`](protocol/cloud.md) — cloud API: auth, rate limits,
  capability gaps
- [`protocol/state.md`](protocol/state.md) — what a device keeps between
  commands, over every mode
- [`security.md`](security.md) — what the LAN protocol does not protect, and
  where the cloud API key lives
- [`versioning.md`](versioning.md) — semver across the six packages, MSRV and
  deprecation policy
- [`deprecations.md`](deprecations.md): what the next breaking release
  removes

See also [`../devices/README.md`](../devices/README.md) for the device database.
