# Govee BLE protocol (`ble` mode)

`ble` is one of the three modes a user can enable per device: see
[`../modes.md`](../modes.md). It is opt-in and never enabled implicitly.

It works within Bluetooth range, and the device does not need to be on the
network. It requires a Bluetooth adapter on the host. Capability coverage
depends on the SKU family and is usually narrower than `lan`.

## Status

Everything below comes from physical units. The device file records the unit
it was taken on: the SKU, the firmware versions and every number measured. Two
families are covered so far, and they do not speak the same dialect. Where they
differ, this page gives both layouts and the device file says which one its unit
takes. A third family can differ again.

One exception: **a hidden network (§4) has never been provisioned.** The
trailing flag it takes comes from the phone controller, and no entry in a device file
encodes it.

`packages/rust/src/ble/` carries the transport, behind the cargo feature of the
same name. The bytes come from `devices/*.yaml`. The code matches a reply
against the `reply:` layout that the device file declares for the command that
asked for it, so it never guesses the correlation.

One data point from the LAN work: the raw LAN channel uses a
variable-length dialect prefixed `0xBB`, **distinct** from the 20-byte `0x33`
frames used here. Frames do not port between the two.

## 1. Link

### 1.1 GATT

| | |
| --- | --- |
| Service | `00010203-0405-0607-0809-0a0b0c0d1910` |
| Write characteristic | `00010203-0405-0607-0809-0a0b0c0d2b11`, write **without** response |
| Notify characteristic | `00010203-0405-0607-0809-0a0b0c0d2b10` |

One connection at a time. A connected device stops advertising, so a scan
returns nothing while another controller holds the link. Check that first when
discovery finds no device that is plainly there.

A device that drops a link stays silent for some seconds before it advertises
again. A scan that runs in that interval hears nothing from that device. Other
devices on the air say nothing about it.

### 1.2 Frame format

There is no MTU negotiation. A frame of every `proType` below but `0xA5` is
exactly 20 bytes:

```
| 0: proType | 1: commandType | 2..18: payload, zero-padded | 19: BCC |
```

The BCC is the XOR of bytes 0 to 18. `proType` says what kind of frame it is:

| `proType` | Frame |
| --------- | ----- |
| `0x33` | single write |
| `0xAA` | single read, answered on the notify characteristic |
| `0xA1` | multi-packet write, Wi-Fi provisioning |
| `0xA3` | multi-packet write, music effects |
| `0xA5` | colour from the host. Short frames, and a different checksum: see §8 |
| `0xAB` | single read with a multi-packet answer, the Wi-Fi function list: see §10 |
| `0xEE` | a report that the device sends unasked, after Wi-Fi provisioning: see §7.2 |

A device file writes the layout as a `frame:` that ends in `<pad:20> <xor>`,
which is this shape. `0xA5` is the exception at both ends: its frames are
short, and their last byte is a sum. A device file writes that layout as a
`frame:` that ends in `<sum>` and carries no padding.

### 1.3 Discovery

A device advertises under one of three name families, and the family says how to
read the SKU out of the name:

| Name | SKU |
| ---- | --- |
| `GBK_<SKU>_<4 hex digits>` | the second underscore-separated field |
| `GV<SKU><4 hex digits>`, the SKU starting `H` or `R` | the five characters after `GV` |
| `ihoment_...`, `Govee_...`, `Minger_...` | older name prefixes |

The first two forms were both seen on units here; the third is reported rather
than seen. The four hex digits that end the name carry the last two bytes of the
`lan` identity. In the `GV` form the final byte is one higher. That held on five
units of three families, and nothing else confirms it. Two lights of one model
can share these 16 bits, so a match is a hint and not an identity.

An advertisement carries the Bluetooth address, and the rest of this project
identifies a device by its Wi-Fi MAC. Nothing observed relates the two, so the
transport asks the caller to bind them. The `aa 14` read of §3 answers the
Wi-Fi MAC. The `lan` identity ends with that MAC on some models only, so the
MAC relates the two through the address table of the host: the `lan` scan
reply gives the IP, and the table gives the MAC of that IP.

Trap: the address table can come back empty. On one host, `arp -an` printed
the full table in a shell and nothing in the server process, with exit code 0.

**A name family is not a dialect.** A device that advertises under one of these
names carries the GATT of 1.1; whether it answers the frames of 2 is a
per-device fact, and `devices/<SKU>.yaml` records it.

### 1.4 What a write answers

The device answers a `0x33` write on the notify characteristic, under the two
bytes it was sent with:

```
33 <commandType> <status>
```

A status of `00` says the firmware accepted the frame. It does **not** say the
firmware applied it: a sub-mode the device does not implement is acknowledged
with `00` and then played by nothing. To know that a write took effect, watch
the device or read the state back with §3.

That answer is not a GATT acknowledgement, and no write on this wire gets one:
the write characteristic **refuses** a write with a response, with `Write Not
Permitted`. A frame therefore leaves in one direction only, and a link that
goes down too soon after a write loses it. Nothing reports the loss: the frame
is gone, and the device holds its previous state.

So a program that writes and then ends must hold the link open first. Measure
the wait on the unit: write a value, drop the link after `n` ms, then read the
value back. Record the result as `measurements.ble.write_drain_ms` in the
device file.

### 1.5 The advertisement data

The advertisement carries a six-byte field. It says whether the device encodes
its frames:

```
| 0: flags | 1..2: signature 88 EC | 3..4: pactType, big-endian | 5: pactCode |
```

Bit `0x40` of the flags byte says the device takes encoded frames only: see
§9. The low nibble of the flags byte is a version of the layout; nothing here
depends on it. `pactType` and `pactCode` name a firmware protocol generation.

A platform reads the first two bytes of the field as a 16-bit prefix,
little-endian, and hands the rest over. This layout does not start with such a
prefix, so a reader puts the two bytes back before it reads the layout. A
device file records nothing from this field. It is read live at each scan,
because a firmware update can raise the encoding bit on a device that shipped
without it.

## 2. Writes: `proType` `0x33`

Every frame below is padded with zeros to byte 18, and byte 19 is the BCC.

### 2.1 Power

```
33 01 <0|1>
```

### 2.2 Brightness

```
33 04 <level>
```

One byte, and the scale is a property of the family. One family takes percent,
`1..100`. Another takes the whole byte, `0..255`. The device file carries the
range its unit takes, and nothing derives one scale from the other.

Where the field takes the whole byte, `0` is a level and not an off switch: the
device goes dark and still reports itself on, so only §2.1 turns it off.

The phone controller drives this field over a narrower band than the firmware
accepts. What it offers is therefore not evidence of the range.

### 2.3 Color and white

The byte after the command type is the sub-mode, and it decides the layout of
what follows. Three layouts are known:

```
33 05 15 01 <R G B> <K_hi K_lo> <Rw Gw Bw> <mask>   zones, by mask
33 05 0d    <R G B> <K_hi K_lo> <Rw Gw Bw>          one colour for the device
33 05 02    <R G B> <flag>      <Rw Gw Bw>          older, a flag in place of
                                                    the kelvin field
```

A device answers a sub-mode it does not implement with a success code and then
plays nothing: see §1.4. Read §3 back to tell the two apart.

Color and white are mutually exclusive. A color temperature zeroes the leading
RGB triplet and carries the RGB **rendering** of that temperature in the second
triplet. The firmware does not compute that rendering. The host must send both:
the kelvin value alone leaves the strip dark. Kelvin range 2000..9000.

The layouts with no mask carry one colour for the whole device.

The mask is one bit per zone, least significant bit first, `ceil(count / 8)`
bytes wide. The field has room for 56 bits, and the firmware answers to fewer:
bits past the zone count are inert. That is a firmware limit, not a format
limit. How many zones a unit addresses is in its device file.

Two traps:

- a saturated mask looks exactly like an ignored mask, so "every zone changed"
  is not evidence that the mask was read;
- an out-of-range mask is indistinguishable from a no-op. The codec refuses a
  zone index the mask cannot carry rather than letting the firmware drop it in
  silence.

### 2.4 Brightness of masked zones

```
33 05 15 02 <level> <mask>
```

Sets the zones the mask names to one level, and leaves the rest alone.

The mask field is 4 bytes, least significant byte first: zone 0 is bit 0 of the
first byte. The phone controller writes all four. A unit with 15 zones therefore
leaves the last two bytes zero, which is what the zero padding of §1.2 holds
anyway, so a 2-byte mask builds the same frame on such a unit. A longer unit of
the same product has more zones, and the field is what says a firmware can
address up to 32 of them. How many a given unit reads is a property of that
unit. Read it with `aa 0f` (§3) and record it in its device file.

### 2.5 Per-zone brightness

```
33 05 15 03 <one level per zone>
```

All zones at once, one byte each, in zone order: as many bytes as the unit has
zones. There is no mask here: to leave a zone alone, the frame must repeat the
current level of that zone.

The firmware keeps these levels, and they are separate from the global
brightness of §2.2. Which sub-mode it applies them in is a property of the
family: one applies them in every static color mode of §2.3, another only in
the masked sub-mode and not in the one-color sub-mode. It ignores them in a
scene and in music mode, where it paints the zones itself. A unit whose levels
hold a ramp therefore fades from one end to the other on a solid color, and
looks correct on every animation. The device file says which sub-mode a unit
needs.

Trap: a level frame sent in a sub-mode that ignores it changes nothing and
reports nothing. Paint the zones with §2.3 first, then dim them.

The phone controller does not expose this setting, so the frame above is the only
way to change it. Read the levels back with `aa a5 <group>` (§3): three zones
per group, and the only read that reports them.

### 2.6 Zone interpolation

```
33 a3 <0|1>
```

Sets whether the firmware interpolates between zones. The interpolation wraps
from the last zone back to the first. `0` gives hard-edged zones.

It is the same user setting the LAN segment channel carries as the first byte of
its payload. The color frame above has no room left for it, so this mode gives
it a frame of its own. This is not a fade over time: two colors sent one after
the other cut to each other either way. The setting changes the boundary between
two zones painted differently.

A device with no zones can accept this frame and change nothing observable, in
either position. Another answered nothing at all, where every other `0x33` write
got the acknowledgement of §1.4. Read §7 before you conclude from that silence.

Where a firmware fades from one colour to the next, this is not the frame that
turns the fade off. A second command type carries the setting on another family:

```
33 14 <0|1>
```

Do not treat it as an alternative everywhere. On a family where `aa 14` reads
the Wi-Fi MAC of §3, `33 14` answered nothing and changed nothing. No frame that
turns a colour fade off was found.

### 2.7 Music sub-mode

```
33 05 <sub-mode> <effect> <sensitivity> <soft> <0|1> <R G B>
```

The device listens on its own microphone and renders what it hears. The
sub-mode byte is a property of the family: two families answer to 19, and 14,
17, 3 and 22, which other dialects carry, are acknowledged with a success code
and then played by nothing: see §1.4. The device file says which one its unit
takes.

The fields:

- `effect` selects the rendering. Which identifiers a firmware renders is a
  property of the family: one renders `0..7`, another renders a music effect at
  `0` and at `1`, a fixed white at `2`, and nothing above that. An identifier is
  not a name: a device file records the ones somebody watched on its unit, and
  this project maps none of them to an effect.
- `sensitivity` is how loud a sound must be to move the light. The phone
  controller drives it over a hundred values.
- `soft` chooses between two renderings of the same effect: `0` is sharp on the
  beat and `1` runs in fades. It was told apart on one family and changes
  nothing observable on another. The device file says which.
- The last flag chooses the colors. `0` lets the firmware choose them and
  ignores the triplet, which the device keeps stored. `1` plays the triplet.

Four traps:

- no read reports what this frame carried. One family stores every byte and
  reports it back at §3, an effect it does not render included; another answers
  a fixed payload that echoes nothing a caller wrote. A read is not evidence
  that the device plays what it names, and a read that echoes nothing is not
  evidence that the frame was dropped;
- the phone controller also offers its own microphone as the source. That is
  not a field of this frame. It is the channel of §8;
- an identifier the firmware renders nothing for leaves the light on what the
  frame before it rendered. Turn the device off between two identifiers, or a
  value that renders nothing reads as the rendering it kept;
- another firmware answers an identifier it does not know with one same effect
  instead. A rendering is therefore no evidence that an identifier names an
  effect of its own: walk the identifiers from a state that renders nothing,
  such as a solid color, and compare the renderings to each other.

## 3. Reads: `proType` `0xAA`

Each read is answered on the notify characteristic, under the same two leading
bytes it was asked with.

| Frame | Answer |
| ----- | ------ |
| `aa 01` | `aa 01 <0\|1>`: power |
| `aa 04` | `aa 04 <1..100>`: brightness |
| `aa 0f` | segment count, one byte |
| `aa 40` | IC count, 16-bit big-endian; matches the LAN native resolution |
| `aa 05` | the live sub-mode, then its payload |
| `aa 14` | Wi-Fi MAC, 6 bytes. See the trap below |
| `aa 20` | hard version, ASCII |
| `aa 21` | soft version, ASCII |
| `aa 06` | a version, ASCII. See the trap below |
| `aa 07 03` | a version, ASCII. The `03` is part of the request, and the answer repeats it |
| `aa ab` | dynamic API type, then the hidden-network flag. Two bytes. See §4 |
| `aa a5 <group>` | brightness and color for three zones. Groups are 1-based, five of them |

A read frame can carry a sub-type byte, as `aa 07 03` does. The same frame
without it gets no answer at all, which looks exactly like an unimplemented
read: see §7.

Five of these are traps:

- **The `lan` identity does not always end with the MAC of `aa 14`.** On
  some models it does. On others the two differ, sometimes in the first bytes
  only. Match the MAC against the address table of the host: see 1.3.

- **What `aa 05` reports depends on the family.** On one it mirrors back codes
  the device never played, and the device file declares no command for it. On
  another it reports what is playing: a colour write moves it to the colour
  sub-mode carrying that colour. The device file says which.
- **`aa a5` reports the stored color sub-mode**, not the live render. Nobody
  established the byte layout of its answer, so the device file sends the read
  and declares no `reply:` for it.
- **`aa 07 11` gets no reply at all.** That is indistinguishable from an
  unimplemented feature: see §7. The sub-type is what the answer depends on:
  `aa 07 03` answers on the same device.
- **Four version reads, and how many modules they name depends on the device.**
  One unit answers `aa 06` with what `aa 21` answers, and `aa 07 03` with what
  `aa 20` answers: two values. Another answers four values that all differ.
  So an answer to `aa 06` or to `aa 07 03` is a version and nothing more. The
  device file records what its unit answered, and names neither after a
  module.

## 4. Wi-Fi provisioning: `proType` `0xA1`, `commandType` `0x11`

Plaintext. No encoding, no seed exchange, no session token: anything within
Bluetooth range during provisioning sees the network password.

`provision_wifi()` runs the whole of this. Provisioning is four writes, in
this order:

1. `33 17 01`: wake the Wi-Fi module. See §2 for the `0x33` frame format.
2. Wait 3 s.
3. The `A1 11` transfer below.
4. `33 17 00`: release the module.

Step 1 is not optional. A transfer sent on its own left the unit off the
network. The same transfer, 3 s after `33 17 01`, put it on the network and
reached `lan` mode.

The payload is

```
[len_ssid][ssid utf8][len_pwd][pwd utf8][runMode][tz_h][iotVer][tz_min]
```

optionally followed by

```
[len_api_hi][len_api_lo][api url utf8]
```

An empty password is the single byte `0x00`. `runMode` and `iotVer` are `0` in
production. `tz_h` and `tz_min` are separate bytes, hours and minutes, not a
combined offset in minutes, and not a fraction. Nobody observed a negative
offset.

The API block is sent when `aa ab` (§3) answers with a type. Type 2 means
`https://device.govee.com`. Type 1 means `http://app.govee.com`.

`aa ab` answers a second byte after the type: the hidden-network flag. A device
that answers `1` takes one more byte at the end of the payload, `1` for a
hidden network and `0` for a visible one. With no API block that byte is the
third of `00 00 <flag>` instead. **Nobody provisioned a hidden network**, and no
device file encodes the flag: the unit here answers `0`.

Cut the payload into 16-byte pieces. The data of each piece starts at byte 3:

```
A1 11 00 <nb_packets> 00 ...   start
A1 11 <i> <16 bytes>           i = 1..nb_packets
A1 11 FF ...                   end
```

Worked example: SSID `Test`, password `abc`, UTC+2, no API block:

```
payload  04 54657374 03 616263 00 02 00 00           (13 bytes)
start    a1110001000000000000000000000000000000b1
data 1   a1110104546573740361626300020000000000e2
end      a111ff000000000000000000000000000000004f
```

Write 300 ms between two frames of the transfer. This is the pace the phone
controller keeps, for every device. The evidence on a faster pace does not
agree. One unit dropped a transfer paced at the write budget of §5: it
answered nothing, and it stayed off the network. Later, a unit of the same
model and a unit of another model each accepted a transfer whose frames the
host wrote back to back, and both joined. Nobody established what the first
unit needed, so keep the 300 ms pace.

Status comes back on the notify characteristic as `A1 11 <status>`; `0` means
accepted. The device answers the transfer once, after the closing frame, and
not once per frame. The device file reads it with a `reply:` in the `chunk:`
block, and `provision_wifi()` reports what it carried. An accepted transfer
still says nothing about the network: watch the network for that.

After the transfer, a device can report the join unasked, as `EE 11
<status>` on the notify characteristic: `0` says that it joined. The report
comes seconds after the closing frame. A device can then drop the link by
itself, and a release written after that finds no link. Nobody established that
every model sends the report: a host that waits for it needs a limit.

## 5. Throughput

A read round trip over this mode is slower than one over `lan`, and a device
accepts only so many writes a second. Past that, the failure is not a dropped
frame: a burst leaves the firmware unresponsive for seconds. The transport
therefore paces writes against a budget, and does not trust a caller to do it.

The budget, the sustained rate, the burst ceiling and the recovery time are
properties of a unit, a host adapter and a radio environment. They are not
properties of a SKU. They live in the `measurements.ble` block of the device
file, and nowhere else.

The transport reads `write_budget_hz` for the device it writes to, so two
devices on one adapter are paced apart. A file that records none falls back to
the one budget anybody measured, which is a starting point and not a claim
about that device.

A repaint over §2.3 costs one write per distinct color, so a frame rate over
this mode falls with the number of colors in it.

## 6. Chunked writes: `proType` `0xA3`

A payload too long for one frame travels here. The cutting differs from §4 in
three ways, and each one is what makes a transfer built like §4 fail:

- The header carries payload bytes. It does not open the transfer and stop.
- The **closing frame carries the last piece.** Index `0xFF` is not an empty
  end marker.
- The count byte in the header is the number of frames in the transfer, the
  header and the closing frame included. It does not count data frames.

`commandType` `0x41` is a music effect, and §6.2 is that one. `0x58` is a
drawing on a grid, and §6.3 is that one. `0x03` is a drawing over the LEDs
of a strip, and §6.4 is that one. `0x01` and `0x02` are scenes, and §6.5 is
that one. Two more command types ride the same channel: `0x07` and `0x0A`.
They are not implemented. Which cutter each one takes was not established, and
no transfer of that kind has been sent to a device.

### 6.1 The cutting

The first byte of a frame is the `proType`, the second is the index. The header
is index `0x00` and the closing frame is index `0xFF`:

```
A3 00 01 <frames> <commandType> <sub-command> <13 bytes>   header
A3 <i>   <17 bytes>                                        i = 1..
A3 FF    <last piece, up to 17 bytes>                      closing frame
```

Byte 2 of the header is `0x01` on every transfer seen here. Byte 3 counts the
frames: `2` where the body fits the header and the closing frame, and one more
per data frame after that. The header holds `15 - n` payload bytes, where `n`
is the number of command bytes after byte 3: two of them for music, so 13.

Each piece is zero-padded out to its 17 bytes before the checksum, so a short
last piece looks like a full one with zeros after it.

A device file writes this as a `chunk:` block with a `head_size:`, a footer
that reads `${chunk:bytes}`, and `${total}` in the header. See
`devices/schema.yaml`.

### 6.2 Music effects: `commandType` `0x41`

The sub-command byte is the effect. The body is

```
[colour count][R G B]×count[per-effect parameters]
```

and the transfer stores it rather than plays it. What plays it is one frame of
§2.7's sub-mode, carrying the effect and the sensitivity and nothing else:

```
33 05 13 <effect> <sensitivity>
```

This is why an effect the single §2.7 frame acknowledges can render nothing:
that frame has no room for the parameters, and without a transfer before it the
firmware has none to render. The seven fields §2.7 lists belong to the effects
that need no transfer.

The colour count is one byte and the phone controller allows 1 to 8 entries. Which
parameters follow the colours is a property of the effect, not of the protocol.
`devices/music/tables.yaml` gives them per effect and group of models, as
formulas that read the controls of the effect and the LED count of the device.
Some bytes are not controls: the phone controller works them out from the LED
count alone. The codec passes the bytes through uninterpreted.

Status comes back on the notify characteristic as `A3 <commandType>
<sub-command> <status>`; `0` means accepted. An accepted transfer is not a
rendered effect (§7), and neither is the sub-mode read of §3 echoing it back.

Worked example: effect `0x32`, the seven-colour palette the phone controller sends
with no saved one, and a three-byte tail:

```
body     07 ff0000 ff7f00 ffff00 00ff00 0000ff 00ffff 8b00ff 03 00 63
header   a3000102413207ff0000ff7f00ffff0000ff0054
closing  a3ff0000ff00ffff8b00ff0300630000000000b7
plays it 3305133263000000000000000000000000000074
```

### 6.3 Grid drawings: `commandType` `0x58`

A device whose phone controller shows a grid of cells stores a drawing here,
and plays it with a motion. The device keeps playing it after the sender
stops. The header carries 14 body bytes, because one command byte follows the
frame count.

```
body   5A <background R G B> <background brightness> <show type> <layer count>
       <layer>...
layer  <length:16le> 03 <data length:16le> <data>
       <speed> <layer brightness> <motion> <show type> <priority>
       <duration:16le> 00 00 00 00
data   <group count> (<n> <R G B> <cell>×n)×count
```

- `5A` is the first body byte, and it is not the command type.
- A 16-bit length goes least significant byte first. The layer length counts
  the bytes after it, up to the end of the layer. The data length counts the
  data.
- A group is one color and the cells that take it, one byte each. A cell is
  `row × columns + column`, with row 0 at the top of the grid. A cell in no
  group shows the background.
- Motion 255 holds the drawing still, and 0 twinkles. 1 to 8 move it up,
  down, left, right, then up-left, up-right, down-left and down-right. 9 and
  10 turn it clockwise and anticlockwise.
- The phone controller sends brightness 100, show type 0, priority 1 and a
  duration of `FF FF`.

What plays the transfer is one frame of sub-mode 10:

```
33 05 0A <code:16le> 5A 00
```

The phone controller sends code 800 (`20 03`). Status comes back as
`A3 58 <status>`, then `33 05 00` for the frame that plays it.

A device file writes the lengths with `<span:16le>` and `</span>`, and the
groups with `${cells,colors:groups}`. See `devices/schema.yaml`.

### 6.4 Strip drawings: `commandType` `0x03`

A strip stores a drawing over its LEDs here, and plays it with an effect. The
header carries 14 body bytes. The groups have the layout of §6.3:

```
body   <effect> <speed> <background brightness> <background R G B> <data>
data   <group count> (<n> <R G B> <LED>×n)×count
```

- A LED is its position from the start of the strip, one byte.
- A LED in no group shows the background.
- The effect identifiers are the device's own. Effect 0 can render the
  background and drop the groups, with no error.

The frame that plays it is the frame of §6.3, with `00` in place of `5A`:

```
33 05 0A <code:16le> 00 00
```

The phone controller sends code 800 (`20 03`). Status comes back as
`A3 03 <status>`, then `33 05 00`.

### 6.5 Scenes: `commandType` `0x01` and `0x02`

A scene is a code and a parameter block. The scene library lists them: the
cloud serves one library per model, without an account
([`cloud.md`](cloud.md) 7). Each scene gives a
type, a 16-bit code and base64 parameters. The header carries 14 body bytes,
and the body is the parameter block as the library gives it:

```
A3 00 01 <frames> <type> <14 bytes of parameters>   header
A3 <i> <17 bytes>                                   i = 1..
A3 FF <last piece>                                  closing frame
33 05 04 <code:16le>                                the frame that names the scene
```

- The library's types 1 and 2 go out as the command types `0x01` and `0x02`,
  with the same cutting.
- The library's other types take other command types, and some take another
  parameter layout.
- On a model with a grid of cells, a library type can carry a drawing in the
  layout of 6.3. Its first byte is a marker that the body replaces with the
  first byte of the drawing, and the header carries the command type of the
  drawing. The device file declares this as a second `scene` entry.
- The transfer plays the scene. The last frame sets the code that the device
  reports back. That code is a record, not a check: the device reports it for
  a scene that it does not play.
- A scene with empty parameters is stored on the device. The last frame
  alone plays it.
- An effect can carry parameters of its own for a list of models. Those
  replace the shared ones on a model of that list.

The phone controller offers 12 color choices for a scene of type 1, of type
2, or whose parameters are a drawing of 6.3. It makes them on the host, and
the library carries no data for them:

- The palette of a drawing is the background color, then the group colors.
  The color with the most cells comes first.
- The palette of type 1 or type 2 is the colors in the order of the
  parameters.
- Black, grey, near white and dark colors are not in a palette. A palette
  keeps each color once, and 5 colors at most.
- Choice `n` turns each color of the palette by `30 × n` degrees around the
  hue circle, with the saturation and the value kept. `n` goes from 0 to 11,
  and choice 0 is the scene as the library gives it.
- To play a choice, the phone controller turns each color of the parameters
  by the same angle, and sends the transfer as usual. White channels stay as
  they are. Nothing on the device keeps the choice.
- A device file declares the turn with the `drawing`, `rgb` or `rgbic` field
  and an argument of `role: scene_hue`. See `devices/schema.yaml`.

Where the colors sit in the parameters of type 1 and type 2:

- Type 2 starts with an effect count. Each effect follows behind its length
  byte. In an effect, byte 5 gives the count `M` of 6-byte brightness
  entries. At `i = 6 + 6 × M`, byte `i + 3` gives the count `K` of colors,
  and `K` RGB triples start at `i + 4`. A field of 3 bytes and a field of 4
  bytes close the effect.
- Type 1 starts with a byte that gives the layout in bits 6 to 4, and the
  bytes of one color (3 to 5) in bits 2 to 0. Byte 1 gives the count `N` of
  entries. Bytes 4 and 5 of a color are white channels.
- In layout 0 of type 1, `N` entries of 5 bytes follow, then a color count and
  the colors.
- In layout 1 of type 1, each of the `N` entries carries 5 bytes, then its
  color.
- Parameters must end with the last field of the layout. The phone
  controller offers no choice for other parameters.

## 7. Probing

A failed probe and an unimplemented feature look identical: the firmware answers
nothing either way. Assume a malformed request before concluding that a device
lacks a capability, and re-check after a firmware update. Behavior changes
without notice.

### 7.1 LAN Control

No frame on this wire switches LAN Control, or reads it. The phone controller
switches it over its cloud channel, with a short frame outside the 20-byte
layout of §1.2:

| Frame | Meaning |
| ----- | ------- |
| `ea 01 eb` | read the switch. The answer is 4 bytes, with the state in byte 2 |
| `e3 01 <0\|1> <xor>` | set the switch |

Over `ble`, these frames got no answer and no effect, on three models:

- The short frames as they are, of 3 and 4 bytes.
- The same frames padded to 20 bytes, with the XOR of §1.2.
- `aa ea`, `aa ea 01`, `33 e3 <0|1>` and `33 e3 01 <0|1>`.

A write that turns the switch on left the device absent from a `lan` scan. A
write that turns it off left the device on `lan`. The same links answered
`aa 14`, so the link was not the silent part. As §7 says, this does not
establish that the hardware lacks the command.

A new Wi-Fi provisioning (§4) left LAN Control off on one unit in one run. In
an earlier run on the same unit, the device came back to `lan` after the
transfer. Nobody established what turned it on.

### 7.2 Reports after provisioning

After the transfer of §4, a device sends reports unasked, on the notify
characteristic. Each is a 20-byte frame of §1.2 under `proType` `0xEE`.

| Frame | Meaning |
| ----- | ------- |
| `ee 11 <status>` | the join report: `0` says that the device joined the network |
| `ee 20 01` | seen once, about ten seconds after the join report. Not established |

The join report comes seconds after the closing frame of the transfer. The
phone controller waits up to 60 s for it. One model then dropped the link by
itself, so a release written after the report found no link. Another model
kept the link, and took the release.

## 8. Colour from the host: `proType` `0xA5`

The host computes a colour and writes one frame per colour. The frames are
shorter than 20 bytes and the last byte is the **sum** of the bytes before it,
not the XOR of §1.2:

```
a5 02 90                request, does the device carry this channel
a5 02 83 <R G B>        one colour
```

Byte 1 is `0x02` on both frames. No device answered the request when that byte
held another value, so the byte is part of the address of the channel and not a
length.

The answer to the request differs by family. One device answered `a5 02 10 01`.
Another answered a five-byte constant that carries no `a5` and that two units
of the same model gave alike, so it is a property of the firmware and not of
the unit. Nobody established the layout of either answer. An answer
establishes that the device carries the channel. Silence does not establish the
opposite: one device renders the channel and answers nothing to the request.

`a5 02 83` renders the triplet it carries. Four properties were measured, and
each one is a trap for a caller that treats this as a colour command:

- **The render is temporary.** It survives the link going down. What ends it
  is the firmware asserting the state it stores, once a fixed hold runs out.
  So a device whose stored state is off ends no render, and one whose stored
  state is a colour comes back to that colour. Measure the hold against a
  stored state that is on, and record it as
  `measurements.ble.render_hold_ms` in the device file. Take the reading with
  no other traffic on any mode: a read is a candidate cause, and a write on
  another mode ends the render on its own. The hold depends on the firmware.
  On some, it is shorter than the gap between two frames, so one frame shows
  as a flash. Send a stream of about 20 frames a second to hold the colour.
- **It lights a device whose stored state is off.** The power of §2.1 does not
  gate it.
- **Nothing reports it.** The state reads of §3 keep reporting the stored
  state, and so does the LAN status channel. A read after a render reports what
  the device played before it.
- **The stored brightness scales it.** A triplet of `FF FF FF` is as bright as
  the brightness of §2.2 that the device holds, and `00 00 00` renders dark
  without turning the device off.

A device can carry this channel and answer nothing at all on §2 and §3. The
two are separate implementations in the firmware, so the silence of §7 on one
says nothing about the other. Probe both before you record what a device does.

## 9. The encoded link

A device that sets bit `0x40` of the flags byte (§1.5) takes encoded frames
only. A plaintext frame of §2 or §3 gets no answer at all: the silence is the
same as §7, so the flag is the only sign. The host colour channel of §8 stays
in the clear.

The encoding keeps the frame length, and the XOR checksum of §1.2 is computed
on the plaintext. A reply is decoded the same way.

A handshake runs once, as soon as the link and its notifications are up, and
before any command. It negotiates a session seed, under a base seed every
device of a generation takes:

| Step | Frame, plaintext | Answer, plaintext |
| ---- | ---------------- | ----------------- |
| 1 | `E7 01 <padding> <xor>` | `E7 01 <16-byte session seed> ...` |
| 2 | `E7 02 <padding> <xor>` | the same frame, echoed back |

The padding carries nothing. The session seed covers every frame after step 2.

Where the base seed lives is the owner's call: an SDK that ships it lets anyone
who reads the code drive any device of this generation in range.

## 10. The Wi-Fi function list: `proType` `0xAB`

The device reports which Wi-Fi functions it carries. The phone controller reads
the list before it offers a Wi-Fi setting, such as LAN Control.

The request is a 20-byte frame of §1.2:

```
AB 03 <padding> <xor>
```

The answer is several frames on the notify characteristic. The first one is:

```
| 0: AB | 1: 00 | 2..3: frame count, little-endian | 4: data bytes in the last frame | 5: 03 | 6..18: data | 19: BCC |
```

The frame count counts every frame of the answer, the first one included.
A frame between the first and the last carries `AB <index>`, then 17 data
bytes. The last frame carries `AB FF`, then the number of data bytes that the
first frame gives. Join the data of every frame in order.

The joined data is a count of entries, then the entries:

| Entry | Layout |
| ----- | ------ |
| Common functions | `01 <length> <one function id per byte>` |
| Wi-Fi protocol | `02 <pactType, 16-bit little-endian> <pactCode>`, no length byte |

Function 4 says that the device carries the LAN API that the phone controller
switches with LAN Control (§7.1). The phone controller turns on the LAN
Control setting only for a device that lists it. Other function ids are not
established here.

A device that does not carry the list answers nothing. This silence is the
silence of §7.

A device file declares no entry for this read: a `reply:` matches one frame,
and the answer here spans several.
