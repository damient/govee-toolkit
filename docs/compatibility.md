# Compatibility

Which Govee devices work, in which [modes](modes.md), and how far.

> 🚧 The table below lists every verified device, and how far each mode goes on
> it. `lan` mode is fully exercised, including the undocumented segment channel,
> and so is `ble` mode, Wi-Fi provisioning included. A hidden network is the one
> case nobody provisioned. The other models on Govee's list are untested rather
> than unsupported. They need someone with the hardware to confirm them.

The authoritative data lives in [`../devices/`](../devices/), one YAML file per
SKU or SKU family. This page is the human-readable view of it. The YAML wins on
any disagreement.

Every other model on [Govee's LAN list](lan-supported-devices.md) resolves to
a shared definition in [`../devices/listed/`](../devices/README.md#models-nobody-verified),
which nobody verified on that model. The tables below list device files only.

The two tables below are generated from the device files by
`cargo run -p xtask -- compat`, and CI fails when they drift. Everything else on
this page is written by hand.

## Support levels

| Level | Meaning |
| ----- | ------- |
| **full** | Every capability the hardware has is reachable in this mode |
| **capped** | Every capability the transport carries is reachable, and the transport carries less than the hardware has. A boundary of the transport |
| **partial** | A capability is out of reach because this device file does not reach it yet. Work left |
| **none** | Not reachable in this mode |
| **?** | Not tested yet. The device file spells this `unknown` |

`capped` and `partial` are not the same answer. `capped` says the mode goes as
far as the transport goes: nobody can do better over it, on that device. A
model is `capped` over `cloud` when the account list declares no per-zone
brightness for it. `partial` says this device file falls short of what
the transport carries, so somebody can close the gap. Both list each capability
out of reach, with the reason, under `modes.<mode>.unreachable`.

The level follows from those reasons, and `cargo test` checks it: a mode whose
every unreachable capability is `transport` is `capped`, and one that names an
`unimplemented` or `unprobed` capability is `partial`.

`none` and `?` are not the same answer. `none` says somebody established the
hardware cannot do it; `?` says nobody looked. A failed probe and an
unimplemented feature look identical from outside, so `?` stays until someone
probes it, and enabling an unprobed mode is allowed: that is how it gets
probed.

A mode marked `full`, `capped` or `partial` says what the hardware supports, not
what is enabled: the user chooses which modes to turn on, per device. See
[`modes.md`](modes.md).

## Why a capability is out of reach

`capped` and `partial` both say a mode falls short of the hardware; the device
file says of what, and why. Each capability a mode does not reach is listed
under `modes.<mode>.unreachable` with one of three reasons:

| Reason | Meaning |
| ------ | ------- |
| `transport` | Established that this transport does not carry it. Per-segment brightness over `lan` is one: the channel carries color only, and no command will change that |
| `unimplemented` | The transport carries it, but this device file declares no command for it yet. Work left to do, not a boundary |
| `unprobed` | Nobody checked whether this mode reaches it. The default |

The three are not interchangeable. `transport` is a claim about the protocol and
needs the evidence any other claim needs: the section of
[`protocol/`](protocol/) that establishes it. `unprobed` is what an unanswered
question looks like, and it stays until someone answers it.

On a mode that is `full`, `capped` or `partial`, every capability the hardware
has is either reached or listed here with a reason; `cargo test` fails on one that is
neither. A mode left `unknown` owes no answer, since nobody probed it.

## Support by SKU

A SKU that looks like another is not the same device: lengths differ, and with
them segment counts and native resolution. Candidate aliases stay declared as
such in the device file until someone verifies them.

<!-- generated: support-by-sku -->
| SKU | Family | Name | `lan` | `ble` | `cloud` | Verified |
| --- | ------ | ---- | ----- | ----- | ------- | -------- |
| [H1401](../devices/H1401.yaml) | rgbww-bulb | Smart Bulb | ? | ? | ? | ? |
| [H14A1](../devices/H14A1.yaml) | rgbww-bulb | Smart Bulb | ? | ? | ? | ? |
| [H14B1](../devices/H14B1.yaml) | rgbww-bulb | Smart Bulb | full | full | full | ✅ 2026-12-08 |
| [H6004](../devices/H6004.yaml) | rgbww-bulb | Smart LED Bulb RGBWW | ? | ? | ? | ? |
| [H6006](../devices/H6006.yaml) | rgbww-bulb | Smart LED Bulb RGBWW | ? | ? | ? | ? |
| [H6008](../devices/H6008.yaml) | rgbww-bulb | Smart LED Bulb RGBWW | full | full | full | ✅ 2026-09-22 |
| [H6009](../devices/H6009.yaml) | rgbww-bulb | Smart LED Bulb RGBWW | ? | ? | ? | ? |
| [H600A](../devices/H600A.yaml) | rgbww-bulb | Smart LED Bulb RGBWW | ? | ? | ? | ? |
| [H6010](../devices/H6010.yaml) | rgbww-bulb | Smart LED Bulb RGBWW | ? | ? | ? | ? |
| [H6022](../devices/H6022.yaml) | rgbic-table-lamp | Table Lamp 2 | full | full | capped | ✅ 2026-09-22 |
| [H6046](../devices/H6046.yaml) | rgbic-light-bars | TV Light Bars RGBIC | ? | ? | ? | ? |
| [H6047](../devices/H6047.yaml) | rgbic-light-bars | Gaming Light Bars RGBIC | ? | ? | ? | ? |
| [H6056](../devices/H6056.yaml) | rgbic-light-bars | Light Bars RGBICWW | partial | ? | ? | ✅ 2026-11-21 |
| [H6061](../devices/H6061.yaml) | glide-wall-lights | Glide Hexa Light Panels | ? | ? | ? | ? |
| [H6062](../devices/H6062.yaml) | glide-wall-lights | Glide Wall Light | ? | ? | ? | ? |
| [H6065](../devices/H6065.yaml) | glide-wall-lights | Glide Y Lights | ? | ? | ? | ? |
| [H6066](../devices/H6066.yaml) | glide-wall-lights | Glide Hexa Pro Light Panels | ? | ? | ? | ? |
| [H6067](../devices/H6067.yaml) | glide-wall-lights | Glide Tri Light Panels | ? | ? | ? | ? |
| [H6072](../devices/H6072.yaml) | rgbic-floor-lamp | Floor Lamp RGBICWW | ? | ? | ? | ? |
| [H619A](../devices/H619A.yaml) | rgbic-strip | Pro Strip Lights RGBIC with Alexa (5m) | ? | ? | ? | ? |
| [H619B](../devices/H619B.yaml) | rgbic-strip | Pro Strip Lights RGBIC with Alexa (7.5m) | ? | ? | ? | ? |
| [H619C](../devices/H619C.yaml) | rgbic-strip | Pro Strip Lights RGBIC with Alexa (10m) | ? | ? | ? | ? |
| [H619D](../devices/H619D.yaml) | rgbic-strip | Pro Strip Lights RGBIC with Alexa (2*7.5m) | ? | ? | ? | ? |
| [H619E](../devices/H619E.yaml) | rgbic-strip | Pro Strip Lights RGBIC with Alexa (2*10m) | ? | ? | ? | ? |
| [H619Z](../devices/H619Z.yaml) | rgbic-strip | Pro Strip Lights RGBIC with Alexa (3m) | ? | ? | ? | ? |
| [H61A0](../devices/H61A0.yaml) | rgbic-neon-rope | LED Neon Rope Lights RGBIC (3m) | full | full | full | ✅ 2026-09-22 |
| [H61A1](../devices/H61A1.yaml) | rgbic-neon-rope | LED Neon Rope Lights RGBIC (2m) | ? | ? | ? | ? |
| [H61A2](../devices/H61A2.yaml) | rgbic-neon-rope | LED Neon Rope Lights RGBIC (5m) | ? | ? | ? | ? |
| [H61A3](../devices/H61A3.yaml) | rgbic-neon-rope | LED Neon Rope Lights RGBIC (4m) | ? | ? | ? | ? |
| [H61A5](../devices/H61A5.yaml) | rgbic-neon-rope | LED Neon Rope Lights RGBIC (10m) | ? | ? | ? | ? |
| [H61C2](../devices/H61C2.yaml) | rgbic-neon-rope | Neon Rope Light RGBIC for desks (2m) | ? | ? | ? | ? |
| [H61C3](../devices/H61C3.yaml) | rgbic-neon-rope | Neon Rope Light RGBIC for gaming desk (3m) | ? | ? | ? | ? |
| [H61E0](../devices/H61E0.yaml) | rgbic-strip | LED Strip Light M1 | ? | ? | ? | ? |
| [H61E1](../devices/H61E1.yaml) | rgbic-strip | LED Strip Light M1 | ? | ? | ? | ? |
| [H61F2](../devices/H61F2.yaml) | rgbic-strip | Strip Light 2 Pro (2m) | partial | ? | ? | ✅ 2026-11-21 |
| [H7057](../devices/H7057.yaml) | rgbic-flood-lights | Outdoor Flood Lights 2 (4 Pack) | full | full | full | ✅ 2026-12-18 |
| [H7058](../devices/H7058.yaml) | rgbic-flood-lights | Outdoor Flood Lights 2 (6 Pack) | ? | ? | ? | ? |
| [H70C4](../devices/H70C4.yaml) | rgbic-strip | Christmas String Lights 2 (20m) | full | full | full | ✅ 2026-12-19 |
| [H70C5](../devices/H70C5.yaml) | rgbic-strip | Christmas String Lights 2 (30m) | ? | ? | ? | ? |
| [H70C7](../devices/H70C7.yaml) | rgbic-strip | Christmas String Lights 2 (50m) | ? | ? | ? | ? |
| [H70C9](../devices/H70C9.yaml) | rgbic-strip | Christmas String Lights 2 (100m) | ? | ? | ? | ? |
| [H8022](../devices/H8022.yaml) | rgbic-table-lamp | Table Lamp 2(S) | ? | ? | ? | ? |
| [H8057](../devices/H8057.yaml) | rgbic-flood-lights | Outdoor Flood Lights 2 (4 Pack) | ? | ? | ? | ? |
| [H80C4](../devices/H80C4.yaml) | rgbic-strip | Christmas String Lights 2 (20m) | ? | ? | ? | ? |
| [H80C5](../devices/H80C5.yaml) | rgbic-strip | Christmas String Lights 2 (30m) | ? | ? | ? | ? |
| [R14B1](../devices/R14B1.yaml) | rgbww-bulb | Smart Bulb | ? | ? | ? | ? |
<!-- /generated -->

## Capabilities by SKU

<!-- generated: capabilities-by-sku -->
| SKU | brightness | color | colortemp | music | power | segments |
| --- | ---------- | ----- | --------- | ----- | ----- | -------- |
| H1401 | ✅ | ✅ | ✅ | - | ✅ | - |
| H14A1 | ✅ | ✅ | ✅ | - | ✅ | - |
| H14B1 | ✅ | ✅ | ✅ | - | ✅ | - |
| H6004 | ✅ | ✅ | ✅ | - | ✅ | - |
| H6006 | ✅ | ✅ | ✅ | - | ✅ | - |
| H6008 | ✅ | ✅ | ✅ | - | ✅ | - |
| H6009 | ✅ | ✅ | ✅ | - | ✅ | - |
| H600A | ✅ | ✅ | ✅ | - | ✅ | - |
| H6010 | ✅ | ✅ | ✅ | - | ✅ | - |
| H6022 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| H6046 | ✅ | ✅ | - | - | ✅ | ✅ |
| H6047 | ✅ | ✅ | - | - | ✅ | ✅ |
| H6056 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| H6061 | ✅ | ✅ | ✅ | - | ✅ | ✅ |
| H6062 | ✅ | ✅ | - | - | ✅ | ✅ |
| H6065 | ✅ | ✅ | - | - | ✅ | ✅ |
| H6066 | ✅ | ✅ | ✅ | - | ✅ | ✅ |
| H6067 | ✅ | ✅ | ✅ | - | ✅ | ✅ |
| H6072 | ✅ | ✅ | - | - | ✅ | ✅ |
| H619A | ✅ | ✅ | ✅ | - | ✅ | ✅ |
| H619B | ✅ | ✅ | ✅ | - | ✅ | ✅ |
| H619C | ✅ | ✅ | ✅ | - | ✅ | ✅ |
| H619D | ✅ | ✅ | ✅ | - | ✅ | ✅ |
| H619E | ✅ | ✅ | ✅ | - | ✅ | ✅ |
| H619Z | ✅ | ✅ | ✅ | - | ✅ | ✅ |
| H61A0 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| H61A1 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| H61A2 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| H61A3 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| H61A5 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| H61C2 | ✅ | ✅ | - | - | ✅ | ✅ |
| H61C3 | ✅ | ✅ | - | - | ✅ | ✅ |
| H61E0 | ✅ | ✅ | - | - | ✅ | ✅ |
| H61E1 | ✅ | ✅ | - | - | ✅ | ✅ |
| H61F2 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| H7057 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| H7058 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| H70C4 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| H70C5 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| H70C7 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| H70C9 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| H8022 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| H8057 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| H80C4 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| H80C5 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| R14B1 | ✅ | ✅ | ✅ | - | ✅ | - |
<!-- /generated -->

Capabilities are hardware facts; what is reachable depends on the active mode.
The columns are the capabilities the device files declare, so one no file
declares has no column.
Where the undocumented `razer` channel is implemented, `lan` reaches per-segment
color at one color per LED, but not per-segment brightness.
Where it is implemented, `ble` reaches per-segment brightness and a narrower
per-segment color: fifteen zones by mask, fewer than the LEDs the unit
addresses individually. The device file carries the counts.

## Prerequisites per mode

- **`lan`**: "LAN Control" must be enabled for the device in the Govee Home
  app, and the device must be on the same network as the host. Not every SKU
  exposes the switch: Govee's own list of models that do is mirrored in
  [`lan-supported-devices.md`](lan-supported-devices.md).
- **`ble`**: a Bluetooth adapter on the host, and the device within range. One
  connection at a time: a connected device stops advertising, so a scan run
  while another controller holds the link finds nothing.
- **`cloud`**: a Govee API key, and the device registered to that account.

## Known limitations

Verified on the devices in the table above. Confirm before generalizing to
another:

- **Per-segment brightness travels over `lan` in `ptReal` alone.** The segment
  channel carries color only. `ble` carries it by mask, and `cloud` per zone.
- **Nothing is ever rejected.** Out-of-range values are clamped in silence and
  unknown commands are ignored with no error: a failed probe looks exactly like
  an unsupported feature.
- **`brightness: 0` does not turn a device off**, it is clamped to 1.
- **Segment count and native resolution depend on the length of the unit**, not
  only on the SKU. A measured value for a 5 m strip says nothing about a 3 m one.
- **Firmware updates change behavior without notice.** Re-verify after one; a
  device file records the firmware its numbers were taken on.

## My device is not listed

First check [`lan-supported-devices.md`](lan-supported-devices.md): if Govee
lists it, `lan` mode should work and only needs someone to verify and declare
it.

Adding a device is mostly filling a YAML file and attaching a capture: see
[`../devices/README.md`](../devices/README.md), and
[`../CONTRIBUTING.md`](../CONTRIBUTING.md) for the workflow.
