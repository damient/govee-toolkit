# Device files

One YAML file per device model. A device file says how that model speaks, and
every SDK reads it. An SDK carries the transports (UDP, Bluetooth, HTTP) and
generic parsing, never the protocol of one model.

A **mode** is one way to reach a device: `lan` over your network, `ble` over
Bluetooth, `cloud` over Govee's API. A device file says which modes the
hardware supports, not which ones are on. The user turns modes on per device,
in the runtime configuration — see [`../docs/modes.md`](../docs/modes.md).

- [`schema.yaml`](schema.yaml) — every field, with its rules
- [`families/`](families/) — command tables several models share, pulled in by
  `include:`
- [`listed/`](listed/) — models on Govee's LAN list that no device file
  describes, and the one definition they resolve to
- any `<SKU>.yaml` — a worked example. Start from the model closest to yours.
- [`../docs/compatibility.md`](../docs/compatibility.md) — which devices work,
  generated from these files

## Add a model

1. Copy `schema.yaml` to `<SKU>.yaml`, in capitals: `H6159.yaml`.
2. Fill in `sku`, `family`, `name` and `capabilities`. Leave out a capability
   the hardware lacks, rather than setting it to `false`.
3. Under `modes`, set a support level per mode and list what that mode reaches.
   Put the rest under `unreachable`, with a reason. A mode you did not test
   stays `unknown`: `none` claims the hardware cannot do it, and a failed probe
   looks exactly like a missing feature.
4. Fill in the `commands` table, and describe every undocumented command in
   [`../docs/protocol/lan.md`](../docs/protocol/lan.md) as well. Mark commands
   and arguments with the `role:` values [`schema.yaml`](schema.yaml) lists:
   an SDK finds them by role, because no command name lives in SDK code.
5. Attach a real capture under `../tests/fixtures/lan-captures/<SKU>/`.
   **Redact it first** — git keeps a leaked capture after the fix. The
   checklist is in
   [`../tests/fixtures/README.md`](../tests/fixtures/README.md).
6. Add a conformance vector per command, under
   `../tests/fixtures/golden/<mode>/<SKU>.json`. Its `source` says where the
   bytes come from: a capture, or the documented layout. Only a capture is
   evidence. A model with an empty `verified.by` needs no vector: each of its
   commands must have the layout of a command that a tested file declares
   under the same name. Its modes stay `unknown`.
7. Fill in `verified`: who tested, the firmware version, the date. Write `?` or
   `TODO` for what you did not test. That is a good answer.
8. Run `cargo run -p xtask -- compat` from `../packages/rust` to regenerate the
   compatibility tables. CI fails when they drift.

`cargo test` in [`../packages/rust`](../packages/rust) then checks the file. It
checks the shape only, never whether the device behaves that way.

## One command in several modes

A command's name and its argument names are the contract; the layout is not.
Two modes carry one command in two formats — a `frame:` here, a `payload:`
there — and one call reaches both. So a mode that gains a command another mode
already carries takes the same names. `music` is the example to follow: the six
arguments it declares over `ble` are the six a `lan` entry would declare.

Two rules keep this honest:

- name an argument for what the wire carries, not for what an SDK would like to
  offer. `color_mode` is `0` or `1` because the byte is;
- a mode that cannot carry a field does not get the command with that field
  missing. It declares no command, and the SDK fails and says so.

## Several models in one file

Where several models behave the same in every mode, keep one file and list the
others under `aliases`. Split them as soon as one command differs.

Where several models share part of a dialect to the byte, put that part in
[`families/<name>.yaml`](families/) and name it in each file's `include:`. A
family carries the layout and nothing else: what one unit answered stays in
that model's own file, under `verified:`. Name a family after the wire it
describes, not after a product — a model includes the dialects it speaks.

`cargo run -p xtask -- dupes` reports a command layout two device files declare
and no family carries. CI runs it, so the next model cannot copy a table
instead of including one.

Two mechanisms keep a family usable where one model differs:

- `range: <capability>.<parameter>` on an integer argument takes the bounds
  from that model's `capabilities:`. The number then lives in one place, and a
  family declares a layout several models bound differently.
- `overrides:` patches one field of a command a family brought in — a bound, a
  `notes:`, or `drop:` to remove the command. It reaches no local command: a
  file changes its own command where it writes it. Both are documented in
  [`schema.yaml`](schema.yaml).

## Models nobody verified

[`listed/govee-lan.yaml`](listed/govee-lan.yaml) holds every model on Govee's
list of LAN-capable devices,
[`../docs/lan-supported-devices.json`](../docs/lan-supported-devices.json).
Each model resolves to one shared definition: power, brightness and color, over
`lan` and `cloud`. These are the commands that Govee's documented protocols give
every model. The white temperature is absent there: its range is a property
of the model, and the firmware clamps a value outside it in silence.

[`listed/govee-lan-dimmable.yaml`](listed/govee-lan-dimmable.yaml) takes the
models of the same list for which the phone controller offers no solid color:
projectors, pixel panels and white lights. They resolve to power and
brightness, over `lan` and `cloud`.

`listed/govee-lan-white-<min>-<max>.yaml` takes the models for which the phone
controller offers a white temperature tab and gives one range, in kelvin. They
add `colortemp` over that range to the shared definition.
`listed/govee-lan-dimmable-white-<min>-<max>.yaml` does the same for the models
with no solid color. Where the range depends on the firmware or on the protocol
version that the model reports, the listing takes the range of the newest one.

The `models:` list of these files is written by hand, from the per-model
configuration of the phone controller. A SKU belongs to one listing only.

[`listed/draw.yaml`](listed/draw.yaml) gives a listed model the drawing that
the phone controller offers it, whatever listing holds the model. A row names
the family of the drawing and the cell count, from the per-model configuration
of the phone controller:

- `cells-strip` for a strip of 255 cells or fewer. The row gives the effect
  and the speed that hold the drawing still.
- `cells-grid` for a grid. The row gives the columns and the rows.

The family must have the layout of a command that a tested device file
declares. A model whose drawing has another layout has no row.

The rules:

- a device file wins. A SKU or a verified alias of a device file never resolves
  to the listing;
- every mode of the definition stays `unknown`, and `verified:` stays empty;
- `describe` and `catalog.json` name the listing, so a caller can tell a listed
  model from a verified one;
- `cargo run -p xtask -- lan` writes the `models:` list of `govee-lan.yaml`
  from the JSON file, less the SKUs that another listing names. Do not edit
  that list by hand.

A `candidate_aliases` entry never resolves to the file that names it. Where the
SKU is on the list, it resolves to the listing. To give a listed model more
than the shared definition, write its own device file.

## Music effects

[`music/effects.yaml`](music/effects.yaml) gives each music effect a key and
its names, in the languages of Studio, as the phone controller shows them.
[`music/tables.yaml`](music/tables.yaml) gives, for a group of models, the
effects that the phone controller lists and the value of the `effect`
argument of `role: music` for each. An entry can also give the controls and
the bytes of the effect for that group:
[`music/controls.yaml`](music/controls.yaml) names the controls.

The rules:

- the tables come from the configuration of the phone controller, and nobody
  verified them on a unit. What one unit rendered goes in its `verified:`;
- the phone controller picks a table by firmware version too, so several
  tables can name one model. Such a model gets no table;
- a model with no table shows one effect per value of the `effect` range of
  its device file, with no name;
- an effect whose code is outside that range does not show.
