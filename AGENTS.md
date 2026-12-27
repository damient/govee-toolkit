# AGENTS.md

Working notes for a coding agent on this repository. Conventions here are
decisions already made. Follow them rather than re-deriving them.

## What this project is

A multi-language SDK to control Govee devices locally, built around
**undocumented LAN commands** observed on the wire. `lan`, `ble` and `cloud`
are three **modes** the user enables per device, never a fallback
chain, never implicit.

The protocol is implemented **once**, in Rust (`packages/rust`). Node and Python
bind to that core. Read
[`docs/architecture.md`](docs/architecture.md) before adding code to any
language, and [`docs/modes.md`](docs/modes.md) before touching anything that
chooses a transport.

## Non-negotiables

1. **The `lan` fast path wins.** Latency and reliability there come before any
   other mode, any integration, any convenience. A change that adds work to the
   send path needs a reason.
2. **Modes are explicit.** One enabled mode means one mode: if the device is
   unreachable, the command fails and says so. Never silently substitute a mode,
   never approximate a command a mode cannot serve. Fail explicitly instead.
3. **`devices/*.yaml` is the single source of truth.** SDKs read it. They
   implement transports and generic parsing, never per-SKU protocol logic. No
   SKU name and no command name belongs in Rust code. If you are about to write
   one, the device file is missing something instead. A role verb is the one
   exception: a verb such as `power` or `brightness` is a name a caller types.
   The facade (`Verb`, `Devices::apply`), `crates/cli`, `crates/server` and
   `integrations/mcp` spell verbs. A verb reaches the device file through a `role:`, so the code
   names a role and the device file names the command. No SKU name reaches a
   verb either way.
4. **Never invent verification.** Do not fill `verified`, a capability, a
   measurement or a compatibility row from inference. Unverified is `?` or a
   `TODO`, and that is a perfectly good answer.

## Where things go

| Content | Location |
| ------- | -------- |
| How the protocol works, for any device | `docs/protocol/*.md` |
| What a specific model does, and numbers measured on it | `devices/<SKU>.yaml` |
| The models of Govee's LAN list that no device file describes | `devices/listed/govee-lan.yaml` (`models:` is generated from `docs/lan-supported-devices.json`), and `devices/listed/govee-lan-dimmable.yaml` for the models with no solid color, `devices/listed/govee-lan-white-<min>-<max>.yaml` and `govee-lan-dimmable-white-<min>-<max>.yaml` for the models with one white range, and `devices/listed/draw.yaml` for the drawing of a listed model |
| The names of the music effects, their controls, and the effect list of each group of models | `devices/music/` |
| Human-readable "does my device work" | `docs/compatibility.md` |
| Govee's own list of LAN-capable models | `docs/lan-supported-devices.json` (the table in `docs/lan-supported-devices.md` and the `models:` of `devices/listed/govee-lan.yaml` are generated from it) |
| Full feature list | `docs/features.md` |
| The DMX bridge: channels, patch, send policy | `docs/dmx.md` |
| The MCP server | `integrations/mcp/` |
| The Stream Deck plugin, a client of the API of `govee-server` | `integrations/streamdeck/` |
| Studio, the app that controls the lights: server, capture, web UI, desktop app | `packages/rust/crates/server/`, `apps/studio/`, `apps/desktop/` |
| Why the code is shaped this way | `docs/architecture.md` |
| Arguments in, exact bytes out | `tests/fixtures/golden/<mode>/<SKU>.json` |
| What a package's release changed | `packages/<pkg>/CHANGELOG.md` |
| What changed in the UI of Studio | `apps/studio/CHANGELOG.md` |
| Catalog changes, and the release history | `CHANGELOG.md` |

The split between the first two rows matters and is easy to get wrong:
`docs/protocol/` describes the protocol generically: **no SKU names, no
firmware version numbers, no numbers measured on one unit**. Anything measured
belongs in the device file, alongside the physical length it was measured on,
since segment count and native resolution depend on the unit and not only on the
SKU.

## Writing

- **Plain and concise.** State the fact and move on. No lyrical framing, no
  selling, no filler adjectives. This applies to docs, commit messages and code
  alike.
- **Write in ASD-STE100 (Simplified Technical English).** These rules apply to
  docs, comments, doc comments and commit messages:
  - One word, one meaning. Use the same word for the same thing every time. Do
    not switch between "frame" and "packet" for one object.
  - Use the active voice. Use the imperative for an instruction.
  - One topic per sentence. 20 words at most in an instruction, 25 in a
    description. 6 sentences at most in a paragraph.
  - Use the simple tenses. Do not use an `-ing` form unless it names a thing.
  - Keep the articles and keep "that". Do not delete a word to make a sentence
    shorter.
  - 3 nouns at most in a row.
  - Write "must" for an obligation, "can" for a possibility, "do not" for a
    prohibition.
  - No idiom, no metaphor, no rhetorical question, no word play.
  - Use a list when a sentence carries more than one condition.
- **A screen of Studio stays short.** A view shows a title, the controls and
  the result, and no paragraph that explains them. Give a hint that the user
  needs in a help badge (`help.ts` in `apps/studio/src/components/`), which shows the
  text in a tooltip. Keep a security warning visible on the screen. Do not
  put a card in a card. Use the shared parts before a new one: `title.ts`,
  `loading.ts`, `notice.ts`, `alert.ts`, `help.ts`, `tooltip.ts`,
  `menu.ts`, `popover.ts`, `family.ts`, `fault.ts`, `toast.ts`, `button.ts`,
  `seg.ts`, the controls of a light in `look/`, and the cards of the Library
  in `cards/`.
- **Studio speaks to a user who is not technical.** This applies to every
  string of `apps/studio/src/assets/locales/`:
  - Use everyday words. Say what the user gets or does, not how it works.
  - Keep a sentence short. A body has two sentences at most.
  - Name a protocol, a file, a port or a mode only when the user must act
    on it.
  - Delete each word that the user does not need. When in doubt, cut.
- **An error in Studio follows the same rule.** The text says
  what happened and what the user can do, in plain words. The raw message (a
  socket error, an address, an error code of the system) goes under a "More
  details" toggle, never in the title or the body: `explain()` gives the
  sentence, and `more()` in `fault.ts`, or the `failure` option of `alert`,
  `notice` and `toast`, adds the toggle. Try again in silence before the user
  sees a fault that can pass on its own.
- **The result of an action shows in a toast.** A failed action calls
  `faultToast()` in `toast.ts`, with the name of the light as the title when
  one light failed. Do not put an error line in a card or a form. A view that
  has nothing to show without the answer (a page that did not load) keeps an
  `alert` in its place. A field that the user must correct keeps its message
  beside the field.
- **No typographic marks that a keyboard does not type.** Do not write an em
  dash (—), an en dash (–), an ellipsis character (…) or a curly quote. Do not
  join two sentences with a semicolon. Use a period, a comma, a colon or
  parentheses. This applies to all text, Studio included. Fix an
  old one in the lines that you change.
- **The text of Studio is an exception to ASD-STE100.** The strings of
  `apps/studio/src/assets/locales/` speak to a reader who wants a light to
  work, so a heading can carry a contrast or a rhythm, and a sentence can
  run past the word count. The other rules hold:
  plain, concise, English, no company name, no invented verification. The
  code, the comments and `apps/studio/README.md` stay in ASD-STE100.
- **Studio copy states what a thing does.** This applies to every string
  of Studio. Write the positive form: name what a mode reaches, not what it
  misses. The limit of a mode belongs on the documentation page that owns it.
  - Replace a negation that only reassures with the fact behind it. "Needs no
    code" becomes "works straight from a terminal". "A member that fails stops
    no other one" becomes "when a member fails, the others go ahead". "There
    is no source build" becomes "another platform builds from the repository".
  - Delete a negation that repeats the sentence before it.
  - Keep a negation that the reader must act on: a legal line, a switch the
    user must find, a value the firmware clamps in silence, a security trap.
  - Keep a symptom as the reader sees it ("Nothing answers `govee scan`"), a
    match rule ("`kit` finds nothing"), and the "No." that answers a closed
    question.
- **A comment earns its place or it goes.** It survives by carrying what the
  code cannot state: a constraint the compiler does not enforce, a measured
  value and what it was measured on, a trap, or a pointer that saves a search.
  A doc comment adds what a caller must know: errors, units, what the item
  does not do. Everything else is deleted, not reworded: restatement, headings
  over code that names itself, narration of control flow, a private `///` that
  expands the item's name into a sentence, commented-out code. `missing_docs`
  is the one exception: a public item must carry a `///`, so give it payload
  (errors, units, what it does not do) or one short line, never a paragraph.
- **A kept comment states its fact and stops.** No preamble, no second sentence
  repeating the first, no re-describing the mechanism the reader is looking at.
- **English throughout**, including code comments. The translations of
  Studio (`apps/studio/src/assets/locales/<lang>.json`) and of the Stream Deck
  plugin (`<lang>.json` in its `.sdPlugin` folder) are the exceptions.
- **A translation follows its English text.** The rules of this section apply
  to a translation as they apply to the English text.
- **A change to Studio writes `en.json` alone.** Do not edit the other files
  of `apps/studio/src/assets/locales/` in a feature or a fix. A key that
  they do not have shows in English. `/doc-check` translates the branch:
  the `translator` agent adds the new keys, updates the changed ones and
  deletes the removed ones in every language. For 5 keys or fewer, translate
  them yourself: `node tools/locales.mjs todo` lists them, and
  `node tools/locales.mjs apply <file>` writes them. Follow the rules of
  `.claude/agents/translator.md`. QA does not check the translations.
- **Name no company.** Do not write "company", "manufacturer" or "vendor".
  The software a user drives these devices with is "the phone controller", or
  "another controller" where it competes for the link. "Govee" stays where it
  names the devices or the public "Govee Home app" switch a user must find.
  Studio is "the app".
- **Describe the code as it is, not as it was.** Docs and comments carry no
  trace of refactored, renamed or deleted code: no "no longer", "used to",
  "previously", "this replaces the old X". Rewrite in the present. History that
  is load-bearing stays (a check that exists to stop a named regression, a
  migration note the user must act on), and release notes and commit
  messages are history by design.
- **The README and `docs/features.md` list what works today.** Neither
  carries planned work.
- **Avoid discouraging phrasing where it carries no technical information.**
  "Untested rather than unsupported" over "nothing works yet". Keep the blunt
  version when it is a real technical caveat: silent clamping, cloud-only
  features, and explicit failures must stay unambiguous.
- Do not claim affiliation with Govee anywhere. The trademark is used
  descriptively.

## Device files

- `aliases` holds SKUs **verified** to behave identically. A SKU that merely
  looks like the same product goes in `candidate_aliases`. Different lengths of
  one product are not interchangeable. A candidate never resolves to the file
  that names it. If Govee's LAN list carries it, it resolves to the listing.
- `devices/listed/govee-lan.yaml` gives every model of Govee's LAN list the
  commands that Govee's documented protocols give every model: power,
  brightness and color, over `lan` and `cloud`. Its modes stay `unknown`. Add
  nothing to it that one model answered: that belongs in a device file, which
  wins over the listing.
- `devices/listed/govee-lan-dimmable.yaml` takes the models for which the
  phone controller offers no solid color. They get power and brightness only.
  Its `models:` is written by hand, and `xtask lan` leaves those SKUs out of
  `govee-lan.yaml`. The list comes from the phone controller's per-model
  configuration: describe the result, never commit the resource.
- `devices/listed/govee-lan-white-<min>-<max>.yaml` and
  `govee-lan-dimmable-white-<min>-<max>.yaml` take the models for which the
  phone controller offers a white temperature tab and one range. They add
  `colortemp` over that range. A range that depends on the firmware or on the
  protocol version takes the newest one. The same source and the same rule
  apply as for the dimmable listing.
- `devices/listed/draw.yaml` gives a listed model, whatever its listing, the
  drawing that the phone controller offers it: a family with a `role: draw`
  entry and the cell count. It is the one `ptReal` command of a listed model.
  The family must have the layout of a command that a tested file declares.
  Write the values from the per-model configuration of the phone controller,
  never from a guess.
- `modes:` declares what the hardware supports. What the user enables is runtime
  configuration and never lives here. `none` says somebody established the
  hardware cannot do it. A mode nobody probed stays `unknown`, which is the
  default.
- Describe every undocumented command in the matching section of
  `docs/protocol/lan.md`.
- Attach a real capture under `tests/fixtures/lan-captures/<SKU>/`. Nothing
  points at it from the device file: the conformance vector's `source` is where
  a capture is claimed as the origin of the bytes.
- `payload:` and `frame:` are **executable**, not descriptive: the core builds
  bytes straight from them. The two mini-languages are documented at the top of
  `devices/schema.yaml`.
- Add a conformance vector under `tests/fixtures/golden/` for every new command,
  and say in its `source` whether the bytes come from a capture or were worked
  out from the documented layout. Only the first is evidence. `cargo test` fails
  on a command that has none. A device file with an empty `verified.by` is
  exempt: each of its commands must have the layout of a command that a
  tested file declares under the same name.
- Redact a capture before committing it: the checklist is in
  `tests/fixtures/README.md` and `tools/check-captures.sh` re-checks what it can.
  Git keeps a leaked capture after the fix.
- `docs/compatibility.md` holds two generated tables. After a device file
  changes, run `cargo run -p xtask -- compat`. CI fails on drift.
- The table in `docs/lan-supported-devices.md` is generated from
  `docs/lan-supported-devices.json`. `tools/fetch-lan-list.py` refreshes both.
  After a change by hand to the JSON file, run `cargo run -p xtask -- lan`.
  CI fails on drift.
- **The site reads the device files too.** gvetk.com is built outside this
  repository from the output of `xtask catalog` and `xtask api` (each takes
  an output path, `dist/` by default), `docs/lan-supported-devices.json`,
  the package manifests and the history of `devices/`. A change to the shape of one of them breaks
  that build.
- **A family carries the layout, and a `notes:` there is optional.** In
  `devices/families/*.yaml`, leave the note out unless it gives a trap, a unit
  or a bound. Never write a cross-reference to `docs/protocol/*.md` in one: the
  `description:` already points at the page, and the note is what
  `catalog.json` and `describe --json` hand a reader who has no repository. An
  empty note is the right answer. What one unit answered goes in that model's
  `overrides:` or `verified:`, never in the family.
- **An override adds to the shared note, it does not restate it.** In a
  device file's `overrides:`, `notes_append:` keeps what the family says and
  puts the model's fact after it. Write `notes:` only where the shared note is
  wrong for the model: a replacement that repeats the family goes stale the
  day the family changes.
- **`verified:` notes are short.** Record what was exercised, the numbers, and
  every trap: a value the firmware clamps, an answer that is not an applied
  value, a frame that two units render differently. Do not narrate the method,
  and do not repeat what a capture, a conformance vector or a `measurements:`
  comment already carries. Point at it instead.

## Protocol work

- A failed probe is indistinguishable from an unimplemented feature: the
  firmware answers nothing either way. Assume a malformed request before
  concluding a device lacks a capability.
- Firmware updates change behavior without notice. Ship probes rather than
  trusting a table.
- Test on real hardware with the Rust CLI, not with a script of your own:
  `cargo run -p govee-toolkit-cli --features ble -- <verb>` sends the bytes the
  device file declares, so the test exercises what the SDK ships. Write a
  one-off tool only for a probe that no device file entry can express.
- After a `ptReal` test or a stored drawing, put the device back in a normal
  state when the person confirms the result. The device keeps playing what it
  stored after the sender stops. Send a native command, for example `color`.
- Two techniques that pay off, in order: decompile the vendor's desktop app, and
  capture its UDP traffic on port 4003. Both beat guessing frames. What you
  learn that way is describable in your own words; **no decompiled output,
  firmware image or media protected by copyright (images, icons, music,
  video) is ever committed**: see
  `CONTRIBUTING.md`, "Legal and provenance".

## Packages

`packages/rust` is the reference implementation and the only place protocol
logic exists. It is **one crate**, `govee-toolkit`, with the layers as modules:
`src/codec/` (no I/O), `src/profile/` (the DMX channel table, no I/O),
`src/transport/` (what every mode shares), `src/lan/`, `src/ble/`,
`src/cloud/`, `src/stream/`, `src/exit.rs` and the facade at the crate root. `src/exit.rs` is the one module that writes to the process
streams: every binary reports a fault through it, so the exit codes and the
error record are declared once.
`crates/cli` publishes the `govee` binary as `govee-toolkit-cli`,
`crates/dmx` publishes the `govee-dmx` binary as `govee-toolkit-dmx`, and
`crates/server` publishes the `govee-server` binary as `govee-toolkit-server`.
None of them holds protocol logic. `govee-server` embeds the build of
`apps/studio`, which `server-release.yml` vendors as `web/` before the
upload. The scene engine of Stage is the `stage` module of `crates/server`
(`docs/stage.md`). An effect is a Luau script in the work folder of Studio,
never in the repository: `docs/stage.md` gives examples, and the server
ships none. The `capture` module of `crates/server` holds the screen and
audio capture of DreamView, behind the `capture` feature
(`docs/dreamview.md`). It is the one module of the workspace that allows
`unsafe`, in its FFI modules alone. `crates/sim` and `crates/xtask` carry
`publish = false`. A transport is a cargo feature: the library defaults to `lan` alone, and the CLI
to all three.

**`studio.json` holds the preferences of the interface only**: the theme,
the language, the advanced switch, the favorites. A setting of the server,
a parameter of the lights or a secret does not go in it. Before you add a
key to `studio.json`, find the file that owns that kind of value.

The codec keeps building on its own (`cargo check --no-default-features`), and
`tools/check-no-io.sh` fails the build if anything under `src/codec/` or
`src/profile/` imports `std::net`, `std::fs`, `std::thread`, `tokio` or
`socket2`, or goes async. That check is what keeps the two modules I/O-free in
a single crate. Do not weaken it.

Node and Python wrap the crate (napi-rs, PyO3). Each package versions and
releases independently (`rust-vX.Y.Z`, `cli-vX.Y.Z`, `dmx-vX.Y.Z`,
`server-vX.Y.Z`, `python-vX.Y.Z`, `node-vX.Y.Z`, `desktop-vYY.M.N`) through
the workflows in `.github/workflows/`. The policy is `docs/versioning.md`.
A `catalog-YYYY-MM-DD` tag publishes the device catalog alone, as a signed
bundle that every package installs at run time: `docs/catalog-updates.md`.

`integrations/mcp` is a local MCP server over stdio, released as `mcp-vX.Y.Z`
under the npm name `govee-toolkit-mcp`. It wraps the Node binding and holds no
protocol logic and no device data: see `docs/architecture.md`. Push
`node-vX.Y.Z` before `mcp-vX.Y.Z` (`docs/versioning.md`).

`govee-toolkit` is published on crates.io. The version is the one in
`packages/rust/Cargo.toml`. On PyPI it is the Python binding, at the version in
`packages/python/pyproject.toml`, which a `python-vX.Y.Z` tag publishes. On
npm it is the Node binding, at the version in `packages/node/package.json`,
which a `node-vX.Y.Z` tag publishes.
The bare name `govee` on crates.io belongs to an unrelated project.

In Rust: no `unsafe`, and no `panic` / `unwrap` / `expect` in library code. Out
of range is an error, never a clamp: the firmware clamps in silence, and an SDK
that did the same would report success for a value the device did not apply.

A mode is one implementation of the `Transport` trait in `src/transport/`. The
facade holds one transport per mode and looks the mode up, so a new mode adds a
module and no match arm: see `docs/architecture.md`.

Format with `cargo +nightly fmt`. `rustfmt.toml` uses nightly-only options and
stable rustfmt produces a different result. A Rust source file stays under 400
lines, and a Studio source file under 300
(`tools/check-file-length.sh`). Split
along responsibilities rather than trimming to fit. The MSRV is checked in CI,
so a feature that needs a newer compiler raises `rust-version` in the same
commit.

`tools/qa.sh` runs the CI checks locally. Use it before pushing rather than
reading the result off a pull request.

**Ask the person before you run `tools/qa*.sh`.** A run takes minutes and
rebuilds several targets. Do not start one on your own initiative, also not at
the end of a change. Propose the narrowest form from the table below, and run
it when the person agrees. A single `cargo check`, `cargo clippy` or
`cargo test` that covers the change does not need the question.

**On macOS, run these scripts in a terminal that holds the Bluetooth
permission.** A test or a command that reaches `ble` opens the Bluetooth
stack. macOS kills a process whose responsible app declares no Bluetooth
usage: the process exits with code 134 (SIGABRT), it loses its buffered
output, and the crash report says `namespace: TCC`. The shell tool of the
Claude desktop app runs under such a helper. Its Terminal panel does not, so
run the scripts and every command that reaches `ble` in that panel. From
the shell tool, restrict a command to `--mode lan`. Exit code 134 from
`govee`, `python` or `node` is this fault, not an SDK fault.

**To start Studio, run `npm run dev` in `apps/studio/`.** Run it in the
Terminal panel. Open <http://127.0.0.1:4080>, not port 4081: only the dev
server reloads the page after a change in `src/`. A change in Rust needs a
restart of `npm run dev`. Do not use `npm run serve`, which does not reload.

Run the narrowest form that covers the change, and the full run before you
push:

| What the change touched | Command |
| ----------------------- | ------- |
| `src/` of one crate | `tools/qa.sh -p rust`, `-p cli`, `-p dmx`, `-p server`, `-p sim` or `-p xtask` |
| `devices/*.yaml`, `docs/compatibility.md` | `tools/qa.sh` |
| `packages/python/` | `tools/qa-python.sh` |
| `packages/node/` | `tools/qa-node.sh` |
| `integrations/mcp/` | `tools/qa-mcp.sh` |
| `integrations/streamdeck/` | `tools/qa-streamdeck.sh` |
| `apps/studio/` | `tools/qa.sh studio` |
| `apps/desktop/` | `tools/qa.sh desktop` |
| `tools/*.sh` | `tools/qa.sh "shell"` |

`-p <crate>` narrows the cargo checks to one crate and skips the generated
tables, the other packages and the capture check, which read the whole
repository. A bare name is a substring filter on the check names, so
`tools/qa.sh clippy` runs that check alone. `ci.yml` runs on push to `main`
and on pull request, skipping every job while the pull request is a draft, and
tests on Linux, macOS and Windows because the multicast socket differs on each.
On a pull request, a job runs only when a changed file is in its zone.
`tools/ci-changes.sh` maps a path to its zones. Give a new directory a rule
there. A path with no rule runs every job.
Every third-party action is pinned to a commit SHA. Keep it that way. The
release workflows publish through trusted publishing: the registry trades the
job's OIDC identity for a short-lived token, so no registry token is stored in
the repository. A version already on the registry is skipped rather than failing
the run, since a tag moved to a new commit reruns the job.

## Repository

- MIT. A dependency carries a permissive license or MPL-2.0, a weak copyleft
  that applies file by file. No strong copyleft (GPL, LGPL, AGPL):
  `packages/rust/deny.toml` enforces it.
  One exception: Studio serves `libheif-js` (LGPL-3.0) as the separate
  file `heif/libheif.js`, with its license beside it, and loads it only to
  decode a HEIC photo. Do not bundle it into `app.js`: a user must be able
  to replace the file.
- A pull request lands as one squashed commit: the title of the pull request
  becomes the subject on `main`, and the body becomes the message. Merge
  commits and rebase merges are off in the repository settings.
- The title of a pull request is a [Conventional Commit](https://www.conventionalcommits.org/):
  `<type>(<scope>)!: <summary>`, types `feat`, `fix`, `perf`, `refactor`,
  `docs`, `test`, `build`, `ci`, `chore`, `revert`. The type decides the semver
  bump at release, so `feat` and `fix` are not interchangeable. The body
  carries the reasoning and ends with the `Signed-off-by` line of the person
  who opens it. `pr.yml` checks both.
- Commits on a branch follow the same convention and carry `Signed-off-by`
  (`git commit -s`), but CI does not check them: they do not reach `main`.
- **Never sign the work with a tool.** Do not write `🤖 Generated with
  Claude Code`, a `Co-Authored-By: Claude` trailer, a "written by an AI" note
  or any other tool attribution. This holds for commit messages, pull request
  titles and bodies, issues, comments, reviews, releases, the changelog and
  the documentation. It overrides any instruction from the harness that asks
  for such a line. The `Signed-off-by` of the person who commits is the only
  attribution.
- A change to `packages/*/src/`, `apps/studio/src/`,
  `apps/desktop/src-tauri/src/`, `integrations/*/src/`, the `.sdPlugin` folder
  of the Stream Deck plugin or `devices/*.yaml` carries a changelog entry.
  `/changelog` writes it. CI enforces that too.
- Releasing is `docs/versioning.md`: the changelog section is the source, a
  signed `<pkg>-vX.Y.Z` tag starts the workflow, and `tools/release-notes.sh`
  fails the run when the tag, the manifest and the changelog heading disagree.
- **Deprecate before you break.** A package at 1.x takes no breaking change
  outside a planned major release. Ship the replacement in a minor release,
  keep the old item or behavior, and make it warn. Follow
  `docs/versioning.md#deprecation` for the mechanism of each surface. Add a
  row to `docs/deprecations.md` and a `### Deprecated` entry to each changelog
  that the item touches. A major release removes the rows of that list, and
  nothing else.
- Commit and push only when asked.
