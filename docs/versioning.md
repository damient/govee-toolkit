# Versioning and compatibility

Eight packages release independently off one shared core. This page is the rule
they follow, written before the first release rather than after the second one
breaks.

## Where the changelogs are

Each package keeps its own:
[`rust`](../packages/rust/CHANGELOG.md),
[`cli`](../packages/rust/crates/cli/CHANGELOG.md),
[`python`](../packages/python/CHANGELOG.md),
[`node`](../packages/node/CHANGELOG.md),
[`dmx`](../packages/rust/crates/dmx/CHANGELOG.md),
[`server`](../packages/rust/crates/server/CHANGELOG.md),
[`mcp`](../integrations/mcp/CHANGELOG.md),
[`desktop`](../apps/desktop/CHANGELOG.md). The root
[`CHANGELOG.md`](../CHANGELOG.md) carries what belongs to no package (the
device catalog, the documentation, the tooling and CI), and indexes the eight.

Studio keeps [its own changelog](../apps/studio/CHANGELOG.md) and a version in
`apps/studio/package.json`, with no tag. `server` and `desktop` carry it. Each
of their releases names the Studio version that it carries.

The Stream Deck plugin keeps
[its own changelog](../integrations/streamdeck/CHANGELOG.md) and a version in
`integrations/streamdeck/package.json` and in the `manifest.json` of the
plugin. It has no tag and no release workflow.

Studio and `desktop` carry one version number, so that the app shows one
number for the two. A cut of one is a cut of the other. The changelog that has
no entries for that number gets no heading. `server` keeps its own number.
`tools/release-notes.sh desktop` fails when the two manifests disagree.

## Calendar versioning

Studio and `desktop` follow calendar versioning, `YY.M.N`:

- `YY` is the year of the release, on two digits.
- `M` is the month, with no leading zero.
- `N` counts the releases of that month, from 0.

The first release of December 2026 is `26.12.0`, the next one `26.12.1`. The
first release of January 2027 is `27.1.0`. The number tells a user how recent
the app is. It does not tell what changed: the changelog does.

The year has two digits because a Windows installer refuses a first number
above 255. `YY.M.N` is a valid semver number, so Cargo, npm and Tauri read it
as one, and it sorts after `0.7.0`, the last semver release.

`tools/release-notes.sh desktop` fails when `YY.M` is not the year and the
month of the changelog heading.

## Semver

Every package other than Studio and `desktop` follows
[semantic versioning](https://semver.org/). `rust`,
`cli`, `python`, `node`, `dmx` and `mcp` are at 1.x:

- `x.y.z` → `(x+1).0.0` breaks the public API. It is the breaking bump.
- `x.y.z` → `x.(y+1).0` adds to the public API.
- `x.y.z` → `x.y.(z+1)` fixes a fault and does not change the public API.

`server` is pre-1.0. For it, `0.x.y` → `0.(x+1).0` is the breaking bump, and
`0.x.y` → `0.x.(y+1)` does not break the public API.

The first 1.x version of a package keeps the minor number of its last 0.x
version: `govee-toolkit` 0.16.0 is followed by 1.17.0.

A breaking change gets a changelog entry that says what broke and what to do
instead.

Group the breaking changes into one major release. Until that release, ship
the replacement in a minor release and deprecate the old item, as
[Deprecation](#deprecation) says.

A breaking change can merge before the release that bumps the version. Its
commit declares the break with `!` or a `BREAKING CHANGE:` trailer. CI then
accepts the change against the crate on crates.io. The release workflow checks
the change again against the bumped manifest, before it publishes.

## Tags and packages

| Tag | Package | Registry |
| --- | ------- | -------- |
| `rust-vX.Y.Z` | `govee-toolkit` | crates.io |
| `cli-vX.Y.Z` | `govee-toolkit-cli` | crates.io |
| `dmx-vX.Y.Z` | `govee-toolkit-dmx` | crates.io |
| `server-vX.Y.Z` | `govee-toolkit-server` | crates.io |
| `python-vX.Y.Z` | `govee-toolkit` | PyPI |
| `node-vX.Y.Z` | `govee-toolkit` | npm |
| `mcp-vX.Y.Z` | `govee-toolkit-mcp` | npm |
| `desktop-vYY.M.N` | Studio desktop app | GitHub releases |

Versions are **not** kept in lockstep. Eight packages that move at different
speeds and share a version number would mean publishing seven no-op releases
every time one of them changed.

## One crate, and what a feature means

The protocol lives in a single published crate, `govee-toolkit`. The codec, the
transport and the facade are modules of it. `crates/cli` and `crates/dmx` are
published beside it as `govee-toolkit-cli` and `govee-toolkit-dmx`, and hold no
protocol logic; `crates/sim` and `crates/xtask` are never published.

`govee-toolkit-cli` and `govee-toolkit-dmx` depend on `govee-toolkit` by
version, so the core they need is on crates.io before the crate that wraps it.
Release `rust-vX.Y.Z` first when one pull request changes both.

The CLI's public surface is its command line, not a Rust API: the subcommands,
the exit codes and the JSON output. A change to any of the three is breaking,
and `cargo-semver-checks` cannot see it. The changelog entry is what records
it.

A transport is a **cargo feature**, and a feature is public API. `lan` is on by
default. Every transport turns `transport` on, which carries the facade (the
configuration, the error, the event and the `Transport` trait). Name a mode, not
that feature. Adding a feature (`ble`, `cloud`) is a minor change. Removing
one, or moving an item out of the default set, is breaking: a user who builds
with `--no-default-features` is relying on exactly what is left, and the
codec-only build is a supported configuration, checked in CI.

`govee_toolkit::codec` is public because a binding needs it. It carries the same
promise as the rest of the crate.

## Which binding works with which core

Node, Python and the facade are built from the same workspace commit: a binding
release embeds the core it was built against, so there is no version pair to
match. The core version a binding was built from is recorded in its metadata and
reported at runtime.

## Which binding the MCP server wraps

`govee-toolkit-mcp` depends on the Node binding at an exact version. It ships
`dist/api.json` and `docs/` from its tagged commit, so these files must
describe the binding that it installs:

- The `govee-toolkit` version in `integrations/mcp/package.json` must equal
  the version in `packages/node/package.json`. The release fails otherwise.
- Push `node-vX.Y.Z` first. Push `mcp-vX.Y.Z` when the binding is on npm.
- The release tests the package against the binding on npm, not against the
  binding of the checkout.

The public surface of the MCP server is its tool names, the input schemas and
the output schemas. A tool that is removed or renamed, or a schema field that
is removed, is breaking.

## What counts as public API

Public:

- The facade's exported types, functions and traits.
- The configuration file format of `config.yaml`, and the folders of
  [`modes.md`](modes.md#where-the-files-are).
- The event types an application subscribes to, and the error variants it
  matches on.
- The conformance vector format in `tests/fixtures/golden/`.
- The `devices/` schema and the generated `catalog.json` format.

Not public: the APIs of `crates/sim` and `crates/xtask`, the on-disk device
cache format (it is versioned and discarded when foreign), log and tracing
output, and anything marked `#[doc(hidden)]`.

### What a minor release can add

A minor release can add these items, also to a type without
`#[non_exhaustive]`:

- A variant to a public enum.
- A field to a struct variant of a public enum.
- A public field to a public struct.

Write a `_` arm in a `match` on a public enum of the crate. A struct literal
or a pattern that names every field can fail to compile after a minor
release. A variant number of an enum without `repr` carries no promise.

The lint settings of `cargo-semver-checks` in `packages/rust/Cargo.toml`
apply these rules. The next major release adds `#[non_exhaustive]` to these
types and removes the lint settings.

### The device catalog

The catalog is data, and it is versioned as data rather than as code:

- `devices/*.yaml` declares `schema_version`. An unknown value is a **typed
  error**: a file is never read as if it were the version the build happens to
  understand.
- The catalog version is a date: the first date heading of the catalog
  section of `CHANGELOG.md`. A `catalog-YYYY-MM-DD` tag publishes the signed
  bundle of that version ([`catalog-updates.md`](catalog-updates.md)).
- The generated [`catalog.json`](architecture.md#the-catalog-as-an-artifact)
  carries its own version, independent of any package version.
- **Adding a SKU is additive** and never a breaking change. It ships in a
  catalog release, and in the next patch release of each package.
- **Changing what an existing command means is breaking**: a renamed command, a
  changed argument range, a payload that produces different bytes for the same
  arguments. It is a breaking bump, and it changes the conformance vector, which
  is how a port finds out.
- Correcting a command that was measurably wrong is a bug fix, not a break. The
  changelog says which device files changed and why.

## Releasing

The changelog is the source, and the release is derived from it:

1. The pull request puts the `## [X.Y.Z] — YYYY-MM-DD` heading above the
   entries that have accumulated at the top of the changelog, and bumps the
   version in the package manifest. Both are reviewed there.
2. A signed tag names the package and the version: `git tag -s rust-v0.3.0 -m
   rust-v0.3.0 && git push origin rust-v0.3.0`. Push each tag alone: GitHub
   starts no workflow for a push of more than three tags. Push `rust-v...`
   before `cli-v...`, `dmx-v...` and `server-v...`, which need the core on
   crates.io.
3. The tag starts the package's release workflow. Its first step,
   `tools/ci-passed.sh`, waits for CI on the tagged commit and fails the run
   unless CI passed. After a CI rerun that passes, rerun the release job.
4. The next step runs `tools/release-notes.sh <pkg> <tag>`, which compares the
   tag, the manifest version and the changelog heading, and prints that
   section. Three numbers that disagree fail the run before anything is built.
5. The section becomes the body of the GitHub release, and the workflow
   publishes to the registry.

The desktop app has no registry. `desktop-release.yml` attaches the
installers to the GitHub release of the tag. It also moves the tag
`desktop-latest` to the tagged commit, and puts the same installers on the
release `desktop-latest` under names without a version. The site links to
that release, so the links stay valid from one version to the next.

No registry token is stored in the repository: each workflow publishes through
the registry's trusted publishing, which trades the job's OIDC identity for a
short-lived token. It is configured once per package, on the registry, against
this repository and the workflow file name: crates.io under the crate's
settings, PyPI and npm under the project's. A publish from a workflow the
registry does not know about is refused.

A **new package is published by hand once**, before any of that. crates.io
configures trusted publishing under the crate's settings, and npm under the
project's, so the name has to exist before a workflow can claim it. Publish a
`0.0.0` placeholder that carries the name, the description and the license and
no code, configure the trusted publisher against the release workflow file, and
let the first real version go out under its tag. The alternative is a registry
token in the repository, which the paragraph above rules out.

A version already on the registry is skipped rather than failing the run: a tag
moved to a new commit reruns the whole job, and a registry never takes the same
version twice.

The release history is the repository's releases page, written by that
workflow. The root [`../CHANGELOG.md`](../CHANGELOG.md) carries the version each
manifest declares, and the catalog's own changelog, dated rather than
numbered, since a package embeds the catalog at build time and the date is
what a release pins.

Which number to bump comes from the commit types in the range: a `feat` is a
minor bump, a `fix` a patch, and a `!` or a `BREAKING CHANGE:` trailer the
breaking one: the major bump, or the minor bump for `server`. `CONTRIBUTING.md`
has the convention. Studio and `desktop` take the date instead, as
[Calendar versioning](#calendar-versioning) says.

## MSRV

The minimum supported Rust version is declared in `packages/rust/Cargo.toml` and
checked in CI.

- It is **raised in the same commit as the feature that needs it**, never after
  the fact, and the commit says which feature.
- **A raise is a minor bump**: `x.y` → `x.(y+1)`. It is not a patch: someone
  pinned to an older toolchain finds out from the version number, not from a
  failed build.
- MSRV is not chased upward for its own sake.

## Deprecation

- A public item that is going away is marked `#[deprecated]` with the
  replacement named in the message, and stays for **at least one minor release**
  before it is removed.
- Removal happens in a breaking bump, and only for something that has been
  deprecated in a released version, never deprecated and removed in the same
  one.
- A configuration key follows the same path: it keeps working, and warns once at
  startup, for at least one minor release. It is never silently ignored: an
  ignored key reads as a setting that did not work.
- A device file command is deprecated in the device file, not in code.
- A default behavior that changes, such as a file location, follows the same
  path. The old behavior stays as a fallback that warns, and a breaking bump
  removes it.
- [`deprecations.md`](deprecations.md) lists every deprecated item. The
  commit that deprecates an item adds its row.
- The changelog of each package that the item touches carries it under
  `### Deprecated`. The entry names the replacement.

Each public surface deprecates in its own way:

| Surface | How |
| ------- | --- |
| Rust | `#[deprecated(since = "X.Y.Z", note = "use ...")]` |
| Python | `warnings.warn(..., DeprecationWarning, stacklevel=2)` for an API, `FutureWarning` for a file or a setting that the user must change, and `@deprecated` in the `.pyi` |
| Node | `/** @deprecated use ... */` in the declarations, and `process.emitWarning(..., "DeprecationWarning")` once |
| CLI, `govee-dmx` | The old flag or subcommand stays as an alias and writes a warning through `exit::Writer::warn`. A JSON field is added beside the old one, never in place of it |
| `govee-server` HTTP API, from 1.0 | The old route stays and answers the `Deprecation` and `Sunset` headers |
| MCP server | The old tool name stays as an alias. A schema field is added, never removed |
| Configuration and files | The old key or location keeps working and warns once at startup |

## CI

`cargo-semver-checks` runs on every pull request, against the crate on
crates.io as the baseline: a change to the public API that the version in the
manifest does not account for fails there, not on a registry that never takes a
version back. The rest of what CI runs is in
[`../CONTRIBUTING.md`](../CONTRIBUTING.md).

npm holds the name under a `0.0.0` placeholder; the first real release of the
Node package is still ahead.
