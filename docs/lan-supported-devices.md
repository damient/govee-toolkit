# Devices with LAN control (official Govee list)

Govee publishes the list of models that expose the **LAN Control** switch, along
with the LAN API specification, in its WLAN guide:

<!-- generated: lan-source -->
**Source:** <https://app-h5.govee.com/user-manual/wlan-guide>
**Retrieved:** 2026-12-15
**Entries:** 301
<!-- /generated -->

> ⚠️ This page is a **copy** of Govee's list, kept for offline reference and to
> make the SKUs searchable and linkable. The data is
> [`lan-supported-devices.json`](lan-supported-devices.json), and the table
> below and the `models:` of `devices/listed/govee-lan.yaml` are generated from it. Govee updates its guide
> without notice: the source above wins, and a model missing here may have
> been added after the retrieval date. Re-check the source before concluding a
> device is unsupported.

Being on this list means the device can expose the LAN switch — it says nothing
about which *undocumented* commands it accepts. What this project has actually
verified is tracked separately in [`compatibility.md`](compatibility.md), and
declared per SKU in [`../devices/`](../devices/).

A model with no device file resolves to a shared definition in
[`../devices/listed/`](../devices/README.md#models-nobody-verified), which
nobody verified on that model. The `Definition` column names the device file of
a model, or marks the model as listed.

## Enabling LAN control

1. Add the device to the Govee Home app and make sure its Wi-Fi is connected.
2. Turn on the **LAN** switch on the device's Settings page.

If the device is on the list below but the LAN switch is not visible, Govee's
instruction is: unplug the device, power it on again, wait about 30 minutes and
check again; if it still does not appear, contact Govee support.

## Supported models

Sorted by SKU. Govee's own list is grouped by product family and unsorted; the
order here is for lookup. The category is the group that Govee's list puts the
model in.

<!-- generated: lan-models -->
| SKU | Model | Category | Definition |
| --- | ----- | -------- | ---------- |
| `H1141` | Govee Linear Pendant Light | Pendant Light | listed, not verified |
| `H1232` | Govee Ceiling Light Pro (38cm, square) | Ceiling Light | listed, not verified |
| `H1252` | Govee Ceiling Light Pro (46cm, square) | Ceiling Light | listed, not verified |
| `H1270` | Govee Ceiling Light Ultra | Ceiling Light | listed, not verified |
| `H12D0` | Govee Sky Ceiling Light | Ceiling Light | listed, not verified |
| `H1310` | Govee Ceiling Fan with Lights | Ceiling Fan Light | listed, not verified |
| `H1311` | Govee Ceiling Fan with Lights | Ceiling Fan Light | listed, not verified |
| `H1312` | Govee Ceiling Fan with Lights | Ceiling Fan Light | listed, not verified |
| `H1370` | Govee Bladeless Ceiling Fan | Ceiling Fan Light | listed, not verified |
| `H1401` | Govee Smart Bulb | LED Bulbs | [`H1401`](../devices/H1401.yaml) |
| `H14A1` | Govee Smart Bulb | LED Bulbs | [`H14A1`](../devices/H14A1.yaml) |
| `H14B1` | Govee Smart Bulb | LED Bulbs | [`H14B1`](../devices/H14B1.yaml) |
| `H14C2` | Govee Edison Bulb | LED Bulbs | listed, not verified |
| `H1630` | Govee Lantern Floor Lamp | Floor Lamps | listed, not verified |
| `H16B0` | Govee Floor Lamp 3 | Floor Lamps | listed, not verified |
| `H16C0` | Govee Floor Lamp 3 Lite | Floor Lamps | listed, not verified |
| `H1771` | Govee Wallwash Table Lamp | Table Lamps | listed, not verified |
| `H1811` | Govee Bubble Projector Light | Projector Light | listed, not verified |
| `H1880` | Govee Tri-Zone Galaxy Light Projector | Projector Light | listed, not verified |
| `H1A42` | Govee LED Strip Light 2 | RGBIC Strip Lights | listed, not verified |
| `H1A43` | Govee LED Strip Light 2 (5m) | RGBIC Strip Lights | listed, not verified |
| `H1A44` | Govee LED Strip Light 2 (10m) | RGBIC Strip Lights | listed, not verified |
| `H1A45` | Govee LED Strip Light 2 (20m) | RGBIC Strip Lights | listed, not verified |
| `H1AA2` | Govee COB Strip Light 2 Pro (2m) | RGBIC Strip Lights | listed, not verified |
| `H1AA5` | Govee COB Strip Light 2 Pro (5m) | RGBIC Strip Lights | listed, not verified |
| `H1AB1` | Govee COB Strip Light 2 (3m) | RGBIC Strip Lights | listed, not verified |
| `H1AB2` | Govee COB Strip Light 2 (5m) | RGBIC Strip Lights | listed, not verified |
| `H1AB3` | Govee COB Strip Light 2 (10m) | RGBIC Strip Lights | listed, not verified |
| `H1B6A` | Govee Strip Light with Tower Kit | RGBIC Strip Lights | listed, not verified |
| `H2800` | Govee Monitor Light Bar | Monitor Lights | listed, not verified |
| `H3010` | Govee Outdoor String Lights 3 | String Lights | listed, not verified |
| `H3011` | Govee Outdoor String Lights 3 | String Lights | listed, not verified |
| `H3012` | Govee Outdoor String Lights 3 | String Lights | listed, not verified |
| `H3013` | Govee Outdoor String Lights 3 | String Lights | listed, not verified |
| `H30D0` | Govee Outdoor Filament String Lights | String Lights | listed, not verified |
| `H30D1` | Govee Outdoor Filament String Lights | String Lights | listed, not verified |
| `H3200` | Govee Outdoor Spotlights Lite | Landscape Lighting | listed, not verified |
| `H3270` | Govee Outdoor TriBeam Spotlights | Landscape Lighting | listed, not verified |
| `H3401` | Govee Outdoor Deck Lights 2 | Landscape Lighting | listed, not verified |
| `H3500` | Govee Outdoor Pathway Lights 2 Lite | Landscape Lighting | listed, not verified |
| `H3501` | Govee Outdoor Pathway Lights 2 Lite | Landscape Lighting | listed, not verified |
| `H3510` | Govee Outdoor Cylinder Pathway Lights | Landscape Lighting | listed, not verified |
| `H3511` | Govee Outdoor Cylinder Pathway Lights | Landscape Lighting | listed, not verified |
| `H3700` | Govee Outdoor Classic Wall Light | Landscape Lighting | listed, not verified |
| `H3751` | Govee Outdoor Wall Light Pro | Landscape Lighting | listed, not verified |
| `H3860` | Govee Holiday Pattern Projector Light | Projector Light | listed, not verified |
| `H3A51` | Permanent Outdoor Lights 2 Pro (30m) | Landscape Lighting | listed, not verified |
| `H3A52` | Permanent Outdoor Lights 2 Pro (45m) | Landscape Lighting | listed, not verified |
| `H3A53` | Permanent Outdoor Lights 2 Pro (60m) | Landscape Lighting | listed, not verified |
| `H6003` | Wi-Fi RGBWW LED Bulb | LED Bulbs | listed, not verified |
| `H6004` | Wi-Fi+BLE RGBWW LED Bulb | LED Bulbs | [`H6004`](../devices/H6004.yaml) |
| `H6006` | Wi-Fi+BLE RGBWW LED Bulb | LED Bulbs | [`H6006`](../devices/H6006.yaml) |
| `H6008` | Wi-Fi+BLE RGBWW LED Bulb | LED Bulbs | [`H6008`](../devices/H6008.yaml) |
| `H6009` | Wi-Fi+BLE RGBWW LED Bulb | LED Bulbs | [`H6009`](../devices/H6009.yaml) |
| `H600A` | Wi-Fi+BLE RGBWW LED Bulb | LED Bulbs | [`H600A`](../devices/H600A.yaml) |
| `H6010` | Wi-Fi+BLE RGBWW LED Bulb | LED Bulbs | [`H6010`](../devices/H6010.yaml) |
| `H601A` | Smart RGBWW LED Downlight (15cm) | Downlight | listed, not verified |
| `H601B` | Smart RGBWW LED Downlight (10cm) | Downlight | listed, not verified |
| `H601C` | Recessed Downlight (15cm) | Downlight | listed, not verified |
| `H6020` | Govee Table Lamp 2 Pro x Sound by JBL | Table Lamps | listed, not verified |
| `H6022` | Govee Table Lamp 2 | Table Lamps | [`H6022`](../devices/H6022.yaml) |
| `H6038` | Govee Wall Sconce | Wall Lights | listed, not verified |
| `H6039` | Govee Wall Sconce | Wall Lights | listed, not verified |
| `H6042` | Govee TV Light Bar 2 | Table Lamps | listed, not verified |
| `H6043` | Govee TV Light Bars 2 | Table Lamps | listed, not verified |
| `H6046` | Govee TV Light Bars RGBIC | Table Lamps | [`H6046`](../devices/H6046.yaml) |
| `H6047` | Govee Gaming Light Bars RGBIC | Table Lamps | [`H6047`](../devices/H6047.yaml) |
| `H6048` | Govee Gaming Light Bars Pro RGBIC | Table Lamps | listed, not verified |
| `H6051` | Govee Table Lamp Lite | Table Lamps | listed, not verified |
| `H6052` | Govee Table Lamp RGBICWW | Table Lamps | listed, not verified |
| `H6056` | Govee Light Bars RGBICWW | Table Lamps | [`H6056`](../devices/H6056.yaml) |
| `H6059` | Govee Night Light Mini | Discontinued | listed, not verified |
| `H6061` | Govee Glide Hexa Light Panels | Wall Lights | [`H6061`](../devices/H6061.yaml) |
| `H6062` | Govee Glide Wall Light | Wall Lights | [`H6062`](../devices/H6062.yaml) |
| `H6063` | Govee Gaming Wall Light | Wall Lights | listed, not verified |
| `H6065` | Govee Glide Y Lights | Wall Lights | [`H6065`](../devices/H6065.yaml) |
| `H6066` | Govee Glide Hexa Pro Light Panels | Wall Lights | [`H6066`](../devices/H6066.yaml) |
| `H6067` | Govee Glide Tri Light Panels | Wall Lights | [`H6067`](../devices/H6067.yaml) |
| `H6069` | Govee Mini Panel Lights | Wall Lights | listed, not verified |
| `H606A` | Govee Glide Hexa Light Panel Ultra | Wall Lights | listed, not verified |
| `H6072` | Govee Floor Lamp RGBICWW | Floor Lamps | [`H6072`](../devices/H6072.yaml) |
| `H6073` | Smart RGB LED Floor Lamp | Floor Lamps | listed, not verified |
| `H6076` | Govee Floor Lamp | Floor Lamps | listed, not verified |
| `H6078` | Govee Cylinder Floor Lamp RGBICWW | Floor Lamps | listed, not verified |
| `H607C` | Govee Floor Lamp 2 RGBICWW | Floor Lamps | listed, not verified |
| `H6087` | Govee Fixture Lights RGBIC | Discontinued | listed, not verified |
| `H6088` | Govee Cube Wall Sconces RGBIC | Wall Lights | listed, not verified |
| `H608A` | String Downlights (5m) | Wall Lights | listed, not verified |
| `H6093` | Star Light Projector (Aurora) | Projector Light | listed, not verified |
| `H6094` | Star Light Projector (Ocean Wave) | Projector Light | listed, not verified |
| `H6095` | Star Light Projector (Nebula) | Projector Light | listed, not verified |
| `H609D` | Govee Galaxy Light Projector 2 Pro | Projector Light | listed, not verified |
| `H60A0` | Ceiling Light (30cm) | Ceiling Light | listed, not verified |
| `H60A1` | Ceiling Light (30cm) | Ceiling Light | listed, not verified |
| `H60A4` | Govee Square Ceiling Light | Ceiling Light | listed, not verified |
| `H60A6` | Govee Ceiling Light Pro (38cm, round) | Ceiling Light | listed, not verified |
| `H60B0` | Govee Uplighter Floor Lamp | Floor Lamps | listed, not verified |
| `H60B1` | Govee Torchiere Floor Lamp | Floor Lamps | listed, not verified |
| `H60B2` | Govee Tree Floor Lamp | Floor Lamps | listed, not verified |
| `H60B3` | Govee Uplighter Floor Lamp | Floor Lamps | listed, not verified |
| `H60C1` | Govee Pendant Light | Pendant Light | listed, not verified |
| `H610A` | Govee Glide Lively Wall Light | Wall Lights | listed, not verified |
| `H610B` | Govee Glide Music Wall Light | Wall Lights | listed, not verified |
| `H6110` | MultiColor with Alexa (2*5m) | RGB Strip Lights | listed, not verified |
| `H6117` | RGBIC with Alexa (2*5m) | RGBIC Strip Lights | listed, not verified |
| `H612A` | Strip Light RGBIC+W (5m) | RGBIC Strip Lights | listed, not verified |
| `H612B` | Strip Light RGBIC+W (7.5m) | RGBIC Strip Lights | listed, not verified |
| `H612C` | Strip Light RGBIC+W (10m) | RGBIC Strip Lights | listed, not verified |
| `H612D` | Strip Light RGBIC+W (2*7.5m) | RGBIC Strip Lights | listed, not verified |
| `H612E` | Strip Light RGBIC+W (2*10m) | RGBIC Strip Lights | listed, not verified |
| `H612F` | Strip Light RGBIC+W (3m) | RGBIC Strip Lights | listed, not verified |
| `H6141` | Smart MultiColor Strip Light (5m) | Strip Lights | listed, not verified |
| `H6143` | Strip Light RGBIC (5m) | RGBIC Strip Lights | listed, not verified |
| `H6144` | Strip Light RGBIC (2*5m) | RGBIC Strip Lights | listed, not verified |
| `H6159` | MultiColor with Alexa (5m) | RGB Strip Lights | listed, not verified |
| `H615A` | RGB Strip Light with Alexa (5m) | RGB Strip Lights | listed, not verified |
| `H615B` | RGB Strip Light with Alexa (10m) | RGB Strip Lights | listed, not verified |
| `H615C` | RGB Strip Light with Alexa (15m) | RGB Strip Lights | listed, not verified |
| `H615D` | RGB Strip Light with Alexa (20m) | RGB Strip Lights | listed, not verified |
| `H615E` | RGB Strip Light with Alexa (30m) | RGB Strip Lights | listed, not verified |
| `H6163` | RGBIC with Alexa (5m) | RGBIC Strip Lights | listed, not verified |
| `H6167` | TV Backlight RGBIC (2.4m) | TV Backlights | listed, not verified |
| `H616C` | Outdoor Strip Lights 2 RGBIC (10m) | Strip Lights | listed, not verified |
| `H616D` | Outdoor Strip Lights 2 RGBIC (2*7.5m) | Strip Lights | listed, not verified |
| `H616E` | Outdoor Strip Lights 2 RGBIC (2*10m) | Strip Lights | listed, not verified |
| `H6173` | Outdoor LED Strip Lights RGBIC (2*10m) | Strip Lights | listed, not verified |
| `H6176` | Outdoor Strip Lights RGBIC (30m) | Strip Lights | listed, not verified |
| `H6182` | Wi-Fi MultiColor TV Strip Light | TV Backlights | listed, not verified |
| `H618A` | Basic Strip Lights RGBIC with Alexa (5m) | RGBIC Strip Lights | listed, not verified |
| `H618C` | Basic Strip Lights RGBIC with Alexa (10m) | RGBIC Strip Lights | listed, not verified |
| `H618E` | Strip Lights RGBIC with Alexa (2*10m) | RGBIC Strip Lights | listed, not verified |
| `H618F` | LED Strip Light RGBIC with Alexa (2*15m) | RGBIC Strip Lights | listed, not verified |
| `H618G` | LED Strip Light RGBIC with Alexa (2*20m) | RGBIC Strip Lights | listed, not verified |
| `H619A` | Pro Strip Lights RGBIC with Alexa (5m) | RGBIC Strip Lights | [`H619A`](../devices/H619A.yaml) |
| `H619B` | Pro Strip Lights RGBIC with Alexa (7.5m) | RGBIC Strip Lights | [`H619B`](../devices/H619B.yaml) |
| `H619C` | Pro Strip Lights RGBIC with Alexa (10m) | RGBIC Strip Lights | [`H619C`](../devices/H619C.yaml) |
| `H619D` | Pro Strip Lights RGBIC with Alexa (2*7.5m) | RGBIC Strip Lights | [`H619D`](../devices/H619D.yaml) |
| `H619E` | Pro Strip Lights RGBIC with Alexa (2*10m) | RGBIC Strip Lights | [`H619E`](../devices/H619E.yaml) |
| `H619Z` | Pro Strip Lights RGBIC with Alexa (3m) | RGBIC Strip Lights | [`H619Z`](../devices/H619Z.yaml) |
| `H61A0` | LED Neon Rope Lights RGBIC (3m) | Neon Rope Light | [`H61A0`](../devices/H61A0.yaml) |
| `H61A1` | LED Neon Rope Lights RGBIC (2m) | Neon Rope Light | [`H61A1`](../devices/H61A1.yaml) |
| `H61A2` | LED Neon Rope Lights RGBIC (5m) | Neon Rope Light | [`H61A2`](../devices/H61A2.yaml) |
| `H61A3` | LED Neon Rope Lights RGBIC (4m) | Neon Rope Light | [`H61A3`](../devices/H61A3.yaml) |
| `H61A5` | LED Neon Rope Lights RGBIC (10m) | Neon Rope Light | [`H61A5`](../devices/H61A5.yaml) |
| `H61A8` | Outdoor Neon Rope Light RGBIC (10m) | Neon Rope Light | listed, not verified |
| `H61A9` | Outdoor Neon Rope Light RGBIC (20m) | Neon Rope Light | listed, not verified |
| `H61B1` | LED Strip Light RGBICW with Cover (5m) | RGBIC Strip Lights | listed, not verified |
| `H61B3` | LED Strip Light RGBIC with Cover (5m) | RGBIC Strip Lights | listed, not verified |
| `H61B6` | LED Strip Light RGBIC with Cover (10m) | RGBIC Strip Lights | listed, not verified |
| `H61B8` | Govee Strip Light with Skyline Kit | RGBIC Strip Lights | listed, not verified |
| `H61B9` | Govee Strip Light with Skyline Kit | RGBIC Strip Lights | listed, not verified |
| `H61BA` | LED Strip Light RGBICW (5m) | RGBIC Strip Lights | listed, not verified |
| `H61BC` | LED Strip Light RGBICW (10m) | RGBIC Strip Lights | listed, not verified |
| `H61BE` | LED Strip Light RGBICW (2*10m) | RGBIC Strip Lights | listed, not verified |
| `H61C2` | Neon Rope Light RGBIC for desks (2m) | Neon Rope Light | [`H61C2`](../devices/H61C2.yaml) |
| `H61C3` | Neon Rope Light RGBIC for gaming desk (3m) | Neon Rope Light | [`H61C3`](../devices/H61C3.yaml) |
| `H61C5` | Neon Rope Light RGBIC for desks (5m) | Neon Rope Light | listed, not verified |
| `H61D2` | Govee Neon Rope Light 2 (2m) | Neon Rope Light | listed, not verified |
| `H61D3` | Govee Neon Rope Light 2 (3m) | Neon Rope Light | listed, not verified |
| `H61D4` | Govee Neon Rope Light 2 (4m) | Neon Rope Light | listed, not verified |
| `H61D5` | Govee Neon Rope Light 2 (5m) | Neon Rope Light | listed, not verified |
| `H61D6` | Govee Neon Rope Light 2 (10m) | Neon Rope Light | listed, not verified |
| `H61E0` | Govee LED Strip Light M1 | RGBIC Strip Lights | [`H61E0`](../devices/H61E0.yaml) |
| `H61E1` | Govee LED Strip Light M1 | RGBIC Strip Lights | [`H61E1`](../devices/H61E1.yaml) |
| `H61E5` | Govee COB Strip Light Pro (3m) | RGBIC Strip Lights | listed, not verified |
| `H61E6` | Govee COB Strip Light Pro (5m) | RGBIC Strip Lights | listed, not verified |
| `H61F2` | Govee Strip Light 2 Pro (2m) | RGBIC Strip Lights | [`H61F2`](../devices/H61F2.yaml) |
| `H61F5` | Govee Strip Light 2 Pro (5m) | RGBIC Strip Lights | listed, not verified |
| `H61F6` | Govee Strip Light 2 Pro (10m) | RGBIC Strip Lights | listed, not verified |
| `H6250` | Govee Christmas 2-in-1 String Lights | Holiday Lights | listed, not verified |
| `H6350` | Sphere Net Lights | Holiday Lights | listed, not verified |
| `H6351` | Sphere Net Lights | Holiday Lights | listed, not verified |
| `H6630` | Govee Gaming Pixel Light | Pixel Light | listed, not verified |
| `H6631` | Govee Gaming Pixel Light | Pixel Light | listed, not verified |
| `H6671` | Govee TV Backlight 2 RGBWIC | TV Backlights | listed, not verified |
| `H6672` | Govee TV Backlight 2 RGBWIC | TV Backlights | listed, not verified |
| `H6800` | Christmas Tree Lights | Holiday Lights | listed, not verified |
| `H6810` | Net Lights (240 LED) | Holiday Lights | listed, not verified |
| `H6811` | Net Lights (480 LED) | Holiday Lights | listed, not verified |
| `H6840` | Cone Tree Lights (1.87m) | Holiday Lights | listed, not verified |
| `H6841` | Cone Tree Lights (2.28m) | Holiday Lights | listed, not verified |
| `H6842` | Cone Tree Lights (2.74m) | Holiday Lights | listed, not verified |
| `H6843` | Cone Tree Lights | Holiday Lights | listed, not verified |
| `H6850` | Govee Ball Lights | Holiday Lights | listed, not verified |
| `H6860` | C9 String Lights | Holiday Lights | listed, not verified |
| `H6861` | C9 String Lights | Holiday Lights | listed, not verified |
| `H6870` | Govee Christmas Sparkle String Lights (20m) | Holiday Lights | listed, not verified |
| `H6871` | Govee Christmas Sparkle String Lights (30m) | Holiday Lights | listed, not verified |
| `H7012` | LED Bulb String Lights | String Lights | listed, not verified |
| `H7013` | LED Bulb String Lights | String Lights | listed, not verified |
| `H7021` | LED Bulb String Lights | String Lights | listed, not verified |
| `H7025` | LED Bulb String Lights | String Lights | listed, not verified |
| `H7026` | Govee Outdoor Clear Bulb String Lights | String Lights | listed, not verified |
| `H7027` | Govee Outdoor Clear Bulb String Lights | String Lights | listed, not verified |
| `H7028` | LED Bulb String Lights | String Lights | listed, not verified |
| `H702A` | Govee Outdoor S14 Bulb String Lights 2 | String Lights | listed, not verified |
| `H702B` | Govee Outdoor S14 Bulb String Lights 2 | String Lights | listed, not verified |
| `H702C` | Govee Outdoor S14 Bulb String Lights 2 | String Lights | listed, not verified |
| `H7030` | LED Bulb String Lights | String Lights | listed, not verified |
| `H7033` | LED Bulb String Lights | String Lights | listed, not verified |
| `H7037` | LED Bulb String Lights | String Lights | listed, not verified |
| `H7038` | LED Bulb String Lights | String Lights | listed, not verified |
| `H7039` | LED Bulb String Lights | String Lights | listed, not verified |
| `H703A` | Dots String Lights (15m) | Landscape Lighting | listed, not verified |
| `H703B` | Dots String Lights (30m) | Landscape Lighting | listed, not verified |
| `H7041` | LED Bulb String Lights | String Lights | listed, not verified |
| `H7042` | LED Bulb String Lights | String Lights | listed, not verified |
| `H7045` | Govee Outdoor Chromatic String Lights | String Lights | listed, not verified |
| `H7046` | Govee Outdoor Chromatic String Lights | String Lights | listed, not verified |
| `H7050` | Smart Ground Lights | Landscape Lighting | listed, not verified |
| `H7051` | Smart Ground Lights | Landscape Lighting | listed, not verified |
| `H7055` | Govee Path Lights RGBIC | Landscape Lighting | listed, not verified |
| `H7056` | Govee Outdoor Pathway Lights 2 | Landscape Lighting | listed, not verified |
| `H7057` | Outdoor Flood Lights 2 (4 Pack) | Landscape Lighting | [`H7057`](../devices/H7057.yaml) |
| `H7058` | Outdoor Flood Lights 2 (6 Pack) | Landscape Lighting | [`H7058`](../devices/H7058.yaml) |
| `H705A` | Permanent Outdoor Lights (30m) | Landscape Lighting | listed, not verified |
| `H705B` | Permanent Outdoor Lights (15m) | Landscape Lighting | listed, not verified |
| `H705D` | Permanent Outdoor Lights 2 (15m) | Landscape Lighting | listed, not verified |
| `H705E` | Permanent Outdoor Lights 2 (30m) | Landscape Lighting | listed, not verified |
| `H705F` | Permanent Outdoor Lights 2 (45m) | Landscape Lighting | listed, not verified |
| `H7060` | Flood Lights RGBIC (4 Pack) | Landscape Lighting | listed, not verified |
| `H7061` | Flood Lights RGBIC (2 Pack) | Landscape Lighting | listed, not verified |
| `H7062` | Flood Lights RGBIC (6 Pack) | Landscape Lighting | listed, not verified |
| `H7063` | Outdoor Triad Flood Light | Landscape Lighting | listed, not verified |
| `H7065` | Govee Spotlights RGBIC | Landscape Lighting | listed, not verified |
| `H7066` | Govee Spotlights RGBIC | Landscape Lighting | listed, not verified |
| `H706A` | Permanent Outdoor Lights Pro (30m) | Landscape Lighting | listed, not verified |
| `H706B` | Permanent Outdoor Lights Pro (45m) | Landscape Lighting | listed, not verified |
| `H706C` | Permanent Outdoor Lights Pro (60m) | Landscape Lighting | listed, not verified |
| `H7070` | Govee Outdoor Projector Light | Projector Light | listed, not verified |
| `H7071` | Govee Outdoor Decoration Projector Light | Projector Light | listed, not verified |
| `H7072` | Govee Outdoor Lamp Post Lights | Landscape Lighting | listed, not verified |
| `H7073` | Govee Outdoor Projector Light | Projector Light | listed, not verified |
| `H7076` | Govee Outdoor UpDown Wall Light | Landscape Lighting | listed, not verified |
| `H707A` | Permanent Outdoor Lights Prism (30m) | Landscape Lighting | listed, not verified |
| `H707B` | Permanent Outdoor Lights Prism (45m) | Landscape Lighting | listed, not verified |
| `H707C` | Permanent Outdoor Lights Prism (60m) | Landscape Lighting | listed, not verified |
| `H7086` | Govee Outdoor Garden Lights | Landscape Lighting | listed, not verified |
| `H7087` | Govee Outdoor Tree Lights | Landscape Lighting | listed, not verified |
| `H7093` | Govee Outdoor Spotlights 2 | Landscape Lighting | listed, not verified |
| `H7094` | Govee Outdoor Spotlights 2 | Landscape Lighting | listed, not verified |
| `H70B1` | Curtain Lights (520 LED) | Curtain Lights | listed, not verified |
| `H70B6` | Govee Curtain Lights Pro | Curtain Lights | listed, not verified |
| `H70B8` | Govee Lightwall | Holiday Lights | listed, not verified |
| `H70BC` | Curtain Lights (400 LED) | Curtain Lights | listed, not verified |
| `H70C1` | String Light RGBIC (10m) | Strip Lights | listed, not verified |
| `H70C2` | String Light RGBIC (20m) | Strip Lights | listed, not verified |
| `H70C4` | Christmas String Lights 2 (20m) | Holiday Lights | [`H70C4`](../devices/H70C4.yaml) |
| `H70C5` | Christmas String Lights 2 (30m) | Holiday Lights | [`H70C5`](../devices/H70C5.yaml) |
| `H70C7` | Christmas String Lights 2 (50m) | Holiday Lights | [`H70C7`](../devices/H70C7.yaml) |
| `H70C9` | Christmas String Lights 2 (100m) | Holiday Lights | [`H70C9`](../devices/H70C9.yaml) |
| `H70D1` | Outdoor Icicle Lights RGBIC (10m) | Holiday Lights | listed, not verified |
| `H70D2` | Outdoor Icicle Lights RGBIC (20m) | Holiday Lights | listed, not verified |
| `H70D3` | Outdoor Icicle Lights RGBIC (30m) | Holiday Lights | listed, not verified |
| `H8015` | Govee Smart Bulb | LED Bulbs | listed, not verified |
| `H801A` | Govee Recessed Downlight | Downlight | listed, not verified |
| `H801B` | Permanent Outdoor Lights (15m) | Landscape Lighting | listed, not verified |
| `H801D` | Govee Recessed Downlight | Downlight | listed, not verified |
| `H8022` | Govee Table Lamp 2(S) | Table Lamps | [`H8022`](../devices/H8022.yaml) |
| `H8025` | Govee Outdoor Clear Bulb String Lights | String Lights | listed, not verified |
| `H8026` | Govee Outdoor Clear Bulb String Lights | String Lights | listed, not verified |
| `H802A` | Basic Strip Lights RGBIC with Alexa (5m) | RGBIC Strip Lights | listed, not verified |
| `H8048` | Govee Gaming Light Bars Pro RGBIC | Table Lamps | listed, not verified |
| `H8057` | Outdoor Flood Lights 2 (4 Pack) | Landscape Lighting | [`H8057`](../devices/H8057.yaml) |
| `H805A` | Permanent Outdoor Lights Elite (30m) | Landscape Lighting | listed, not verified |
| `H805B` | Permanent Outdoor Lights Elite (15m) | Landscape Lighting | listed, not verified |
| `H805C` | Permanent Outdoor Lights Elite (45m) | Landscape Lighting | listed, not verified |
| `H805D` | Permanent Outdoor Lights Elite (55m) | Landscape Lighting | listed, not verified |
| `H8066` | Govee Smart Outdoor Spotlight | Landscape Lighting | listed, not verified |
| `H8067` | Govee Smart Outdoor Spotlights | Landscape Lighting | listed, not verified |
| `H8069` | Govee Mini Panel Lights | Wall Lights | listed, not verified |
| `H806C` | Permanent Outdoor Lights Pro (60m) | Landscape Lighting | listed, not verified |
| `H8076` | Govee Floor Lamp (H8076A) | Floor Lamps | listed, not verified |
| `H807C` | Govee Corner Floor Lamp 2 | Floor Lamps | listed, not verified |
| `H80A1` | Ceiling Light (30cm) | Ceiling Light | listed, not verified |
| `H80A4` | Govee Square Ceiling Light | Ceiling Light | listed, not verified |
| `H80C4` | Christmas String Lights 2 (20m) | Holiday Lights | [`H80C4`](../devices/H80C4.yaml) |
| `H80C5` | Christmas String Lights 2 (30m) | Holiday Lights | [`H80C5`](../devices/H80C5.yaml) |
| `H80D1` | Outdoor Icicle Lights RGBIC (10m) | Holiday Lights | listed, not verified |
| `H8630` | Govee Gaming Pixel Light | Pixel Light | listed, not verified |
| `H8811` | Net Lights (480 LED) | Holiday Lights | listed, not verified |
| `H8840` | Cone Tree Lights | Holiday Lights | listed, not verified |
| `H8841` | Cone Tree Lights | Holiday Lights | listed, not verified |
| `R1250` | Govee Ceiling Light Pro (46cm, round) | Ceiling Light | listed, not verified |
| `R1310` | Govee Ceiling Fan with Lights | Ceiling Fan Light | listed, not verified |
| `R1311` | Govee Ceiling Fan with Lights | Ceiling Fan Light | listed, not verified |
| `R1312` | Govee Ceiling Fan with Lights | Ceiling Fan Light | listed, not verified |
| `R14B1` | Govee Smart Bulb | LED Bulbs | [`R14B1`](../devices/R14B1.yaml) |
| `R14C2` | Govee Edison Bulb | LED Bulbs | listed, not verified |
| `R1501` | Govee Smart Downlight | Downlight | listed, not verified |
| `R1630` | Govee Lantern Floor Lamp S | Floor Lamps | listed, not verified |
| `R1771` | Govee Wallwash Table Lamp | Table Lamps | listed, not verified |
| `R1810` | Govee Star Light Projector (Cosmos) | Projector Light | listed, not verified |
| `R3352` | Govee Outdoor Dual-Head Floodlight | Landscape Lighting | listed, not verified |
| `R3A51` | Permanent Outdoor Lights Pro Dual (30m) | Landscape Lighting | listed, not verified |
| `R60B3` | Govee Uplighter Floor Lamp | Floor Lamps | listed, not verified |
| `R618D` | LED Strip Light RGBIC (15m) | RGBIC Strip Lights | listed, not verified |
| `R6842` | Cone Tree Lights | Holiday Lights | listed, not verified |
| `R6861` | C9 String Lights | Holiday Lights | listed, not verified |
| `R6871` | Govee Christmas Sparkle String Lights | Holiday Lights | listed, not verified |
| `R8067` | Govee Smart Outdoor Spotlights | Landscape Lighting | listed, not verified |
<!-- /generated -->
