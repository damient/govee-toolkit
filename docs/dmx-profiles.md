# DMX profiles

The DMX channel table of each device file, for an operator who patches a desk.
[`dmx.md`](dmx.md) states how the table is derived and what each slot does.

The two tables below are generated from [`../devices/`](../devices/) by
`cargo run -p xtask -- dmx`, and CI fails when they drift. Everything else on
this page is written by hand.

`govee-dmx profile <SKU>` prints the same table for one device, with every
channel and its offset. Use the command to patch one fixture, and this page to
compare devices.

## Personalities

A cell holds how many channels the personality takes. `-` says the device file
gives the bridge no way to drive one channel of it: a capability the hardware
does not have, a capability `lan` does not reach, or a measurement nobody made.
`-` also marks a personality wider than 512 channels: no universe holds it. A
patch that names it is an error when it loads, and it is never truncated to
fit.

<!-- generated: dmx-personalities -->
| SKU | Name | `full` | `segment` | `pixel` |
| --- | ---- | ------ | --------- | ------- |
| [H1401](../devices/H1401.yaml) | Smart Bulb | 6 | - | - |
| [H14A1](../devices/H14A1.yaml) | Smart Bulb | 6 | - | - |
| [H14B1](../devices/H14B1.yaml) | Smart Bulb | 6 | - | - |
| [H6004](../devices/H6004.yaml) | Smart LED Bulb RGBWW | 6 | - | - |
| [H6006](../devices/H6006.yaml) | Smart LED Bulb RGBWW | 6 | - | - |
| [H6008](../devices/H6008.yaml) | Smart LED Bulb RGBWW | 6 | - | - |
| [H6009](../devices/H6009.yaml) | Smart LED Bulb RGBWW | 6 | - | - |
| [H600A](../devices/H600A.yaml) | Smart LED Bulb RGBWW | 6 | - | - |
| [H6010](../devices/H6010.yaml) | Smart LED Bulb RGBWW | 6 | - | - |
| [H6022](../devices/H6022.yaml) | Table Lamp 2 | 6 | 48 | 399 |
| [H6046](../devices/H6046.yaml) | TV Light Bars RGBIC | 6 | 21 | - |
| [H6047](../devices/H6047.yaml) | Gaming Light Bars RGBIC | 6 | 33 | - |
| [H6056](../devices/H6056.yaml) | Light Bars RGBICWW | 6 | 21 | 39 |
| [H6061](../devices/H6061.yaml) | Glide Hexa Light Panels | 6 | 33 | - |
| [H6062](../devices/H6062.yaml) | Glide Wall Light | 6 | 33 | - |
| [H6065](../devices/H6065.yaml) | Glide Y Lights | 6 | 33 | - |
| [H6066](../devices/H6066.yaml) | Glide Hexa Pro Light Panels | 6 | 33 | - |
| [H6067](../devices/H6067.yaml) | Glide Tri Light Panels | 6 | 33 | - |
| [H6072](../devices/H6072.yaml) | Floor Lamp RGBICWW | 6 | 33 | - |
| [H619A](../devices/H619A.yaml) | Pro Strip Lights RGBIC with Alexa (5m) | 6 | 33 | - |
| [H619B](../devices/H619B.yaml) | Pro Strip Lights RGBIC with Alexa (7.5m) | 6 | 33 | - |
| [H619C](../devices/H619C.yaml) | Pro Strip Lights RGBIC with Alexa (10m) | 6 | 33 | - |
| [H619D](../devices/H619D.yaml) | Pro Strip Lights RGBIC with Alexa (2*7.5m) | 6 | 33 | - |
| [H619E](../devices/H619E.yaml) | Pro Strip Lights RGBIC with Alexa (2*10m) | 6 | 33 | - |
| [H619Z](../devices/H619Z.yaml) | Pro Strip Lights RGBIC with Alexa (3m) | 6 | 33 | - |
| [H61A0](../devices/H61A0.yaml) | LED Neon Rope Lights RGBIC (3m) | 6 | 48 | 129 |
| [H61A1](../devices/H61A1.yaml) | LED Neon Rope Lights RGBIC (2m) | 6 | 48 | 87 |
| [H61A2](../devices/H61A2.yaml) | LED Neon Rope Lights RGBIC (5m) | 6 | 48 | 213 |
| [H61A3](../devices/H61A3.yaml) | LED Neon Rope Lights RGBIC (4m) | 6 | 48 | 171 |
| [H61A5](../devices/H61A5.yaml) | LED Neon Rope Lights RGBIC (10m) | 6 | 48 | 423 |
| [H61C2](../devices/H61C2.yaml) | Neon Rope Light RGBIC for desks (2m) | 6 | 33 | - |
| [H61C3](../devices/H61C3.yaml) | Neon Rope Light RGBIC for gaming desk (3m) | 6 | 33 | - |
| [H61E0](../devices/H61E0.yaml) | LED Strip Light M1 | 6 | 33 | - |
| [H61E1](../devices/H61E1.yaml) | LED Strip Light M1 | 6 | 33 | - |
| [H61F2](../devices/H61F2.yaml) | Strip Light 2 Pro (2m) | 6 | 33 | 63 |
| [H7057](../devices/H7057.yaml) | Outdoor Flood Lights 2 (4 Pack) | 6 | - | 15 |
| [H7058](../devices/H7058.yaml) | Outdoor Flood Lights 2 (6 Pack) | 6 | - | 21 |
| [H70C4](../devices/H70C4.yaml) | Christmas String Lights 2 (20m) | 6 | 33 | - |
| [H70C5](../devices/H70C5.yaml) | Christmas String Lights 2 (30m) | 6 | 33 | - |
| [H70C7](../devices/H70C7.yaml) | Christmas String Lights 2 (50m) | 6 | 33 | - |
| [H70C9](../devices/H70C9.yaml) | Christmas String Lights 2 (100m) | 6 | 63 | - |
| [H8022](../devices/H8022.yaml) | Table Lamp 2(S) | 6 | 48 | 399 |
| [H8057](../devices/H8057.yaml) | Outdoor Flood Lights 2 (4 Pack) | 6 | - | 15 |
| [H80C4](../devices/H80C4.yaml) | Christmas String Lights 2 (20m) | 6 | 33 | - |
| [H80C5](../devices/H80C5.yaml) | Christmas String Lights 2 (30m) | 6 | 33 | - |
| [R14B1](../devices/R14B1.yaml) | Smart Bulb | 6 | - | - |
<!-- /generated -->

Channels 1 to 3 are the same on every personality and every model.
Channel 1 is the dimmer: slot 0 powers the device off, and every other slot
powers it on and sets the brightness. Channel 2 is the mode channel. Channel 3
is the white temperature.

A device whose every zone is one addressable LED serves `pixel` alone, because
`segment` would lay out the same table. Where the device file declares
`capabilities.segments.groups`, `segment` lays out that many zones instead:
see [`dmx.md`](dmx.md) 1.2.

## Scaled channels

A DMX slot holds 0 to 255. The dimmer and the white channel scale into the
range the device file declares. The step count says how many distinct values
the 255 carrying slots reach on that device.

A step count below 255 quantizes: the desk sends a smooth fade, and the device
applies steps. That is the resolution of the hardware, and the operator must
know it before the show.

<!-- generated: dmx-scaled-channels -->
| SKU | Dimmer | Dimmer steps | White temperature | White steps |
| --- | ------ | ------------ | ----------------- | ----------- |
| H1401 | 1 to 100 | 100 | 2700 to 6500 | 255 |
| H14A1 | 1 to 100 | 100 | 2700 to 6500 | 255 |
| H14B1 | 1 to 100 | 100 | 2700 to 6500 | 255 |
| H6004 | 1 to 100 | 100 | 2700 to 6500 | 255 |
| H6006 | 1 to 100 | 100 | 2700 to 6500 | 255 |
| H6008 | 1 to 100 | 100 | 2700 to 6500 | 255 |
| H6009 | 1 to 100 | 100 | 2700 to 6500 | 255 |
| H600A | 1 to 100 | 100 | 2700 to 6500 | 255 |
| H6010 | 1 to 100 | 100 | 2700 to 6500 | 255 |
| H6022 | 0 to 100 | 101 | 2700 to 6500 | 255 |
| H6046 | 1 to 100 | 100 | - | - |
| H6047 | 1 to 100 | 100 | - | - |
| H6056 | 1 to 100 | 100 | - | - |
| H6061 | 1 to 100 | 100 | 2000 to 9000 | 255 |
| H6062 | 1 to 100 | 100 | - | - |
| H6065 | 1 to 100 | 100 | - | - |
| H6066 | 1 to 100 | 100 | 2000 to 9000 | 255 |
| H6067 | 1 to 100 | 100 | 2000 to 9000 | 255 |
| H6072 | 1 to 100 | 100 | - | - |
| H619A | 1 to 100 | 100 | 2000 to 9000 | 255 |
| H619B | 1 to 100 | 100 | 2000 to 9000 | 255 |
| H619C | 1 to 100 | 100 | 2000 to 9000 | 255 |
| H619D | 1 to 100 | 100 | 2000 to 9000 | 255 |
| H619E | 1 to 100 | 100 | 2000 to 9000 | 255 |
| H619Z | 1 to 100 | 100 | 2000 to 9000 | 255 |
| H61A0 | 1 to 100 | 100 | 2000 to 9000 | 255 |
| H61A1 | 1 to 100 | 100 | 2000 to 9000 | 255 |
| H61A2 | 1 to 100 | 100 | 2000 to 9000 | 255 |
| H61A3 | 1 to 100 | 100 | 2000 to 9000 | 255 |
| H61A5 | 1 to 100 | 100 | 2000 to 9000 | 255 |
| H61C2 | 1 to 100 | 100 | - | - |
| H61C3 | 1 to 100 | 100 | - | - |
| H61E0 | 1 to 100 | 100 | - | - |
| H61E1 | 1 to 100 | 100 | - | - |
| H61F2 | 1 to 100 | 100 | - | - |
| H7057 | 1 to 100 | 100 | 2700 to 6500 | 255 |
| H7058 | 1 to 100 | 100 | 2700 to 6500 | 255 |
| H70C4 | 1 to 100 | 100 | 2700 to 9000 | 255 |
| H70C5 | 1 to 100 | 100 | 2700 to 9000 | 255 |
| H70C7 | 1 to 100 | 100 | 2700 to 9000 | 255 |
| H70C9 | 1 to 100 | 100 | 2700 to 9000 | 255 |
| H8022 | 0 to 100 | 101 | 2700 to 6500 | 255 |
| H8057 | 1 to 100 | 100 | 2700 to 6500 | 255 |
| H80C4 | 1 to 100 | 100 | 2700 to 9000 | 255 |
| H80C5 | 1 to 100 | 100 | 2700 to 9000 | 255 |
| R14B1 | 1 to 100 | 100 | 2700 to 6500 | 255 |
<!-- /generated -->

Red, green and blue scale into the pair the `lan` color command declares for
each component. Every device file declares the whole byte today, so each slot
goes out as it is. The mode channel is not scaled.
