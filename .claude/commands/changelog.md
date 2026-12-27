---
description: Write the changelog entries for the current branch, in the repository's format
allowed-tools: Bash, Read, Edit, Write, Glob, Grep
---

Write the changelog entries for what the current branch changed.

Arguments: $ARGUMENTS. A package name (`rust`, `python`, `node`) narrows the
work to that file. A version against a package name (`rust 0.9`, `cli 0.4`)
cuts that version as well; see "Cutting a version". The catalog is cut with
every run that writes a catalog entry, with no argument: see "Cutting a
catalog". `catalog --tag` publishes it. `--pr` also brings the pull request
title and body in step with the same set of changes.

## Where an entry goes

| Change | File |
| ------ | ---- |
| A package's public API, features, behavior | `packages/<pkg>/CHANGELOG.md` |
| What a user sees or does in Studio (`apps/studio/`) | `apps/studio/CHANGELOG.md` |
| The MCP server, the Stream Deck plugin | `integrations/<name>/CHANGELOG.md` |
| `devices/*.yaml`, `devices/schema.yaml`, the conformance vectors | `CHANGELOG.md` |

The catalog is shared, so its changelog is shared: one entry serves the three
packages that embed it, rather than the same device fix described three times.
The root file also keeps the index of the packages and the version each manifest
carries.

A change to the docs, `tools/`, the CI or the repository layout gets no entry.
It ships to nobody, its rules live in `CONTRIBUTING.md` and `docs/`, and its
history is the git log.

Studio is the UI that `server` and `desktop` carry. A change to its views goes
in its own file. The `server` file keeps the HTTP API, and the `desktop` file
keeps the window, the installers and the menu.

CI draws the same line: a pull request touching `packages/*/src/`,
`apps/studio/src/`, `apps/desktop/src-tauri/src/`, `integrations/*/src/`, the
`.sdPlugin` folder of the Stream Deck plugin, a `build.rs` or a
`devices/*.yaml` fails without a changed `CHANGELOG.md`, and the
`no-changelog` label is the exception. A branch that touches none of them owes
nothing. Say so and stop rather than inventing an entry.

A change that touches both a package and the catalog gets an entry in each,
written from that file's point of view: the package entry names the API, the
root entry names the data. Never the same sentence twice.

## Format

Keep a Changelog structure, as the large public repositories use it. The header
of each file states what it covers and stops; the format needs no introduction
of its own, and no link to a specification.

```markdown
## [0.3.0] — 2026-04-12

### Added

- `Govee::subscribe()`: the event stream, one `Event` per mode transition.

### Changed

- **Breaking:** `send()` takes `&Args`. Pass a reference at every call site.
```

- In a package file, one `##` heading per version: `## [X.Y.Z] — YYYY-MM-DD`,
  newest first. A version the manifest already declares carries its number with
  no date, and gains the date on the day it is tagged.
- In the root file, the catalog's headings are dates: `### 2026-09-05`,
  newest first, sections at `####`. The catalog has no version of its own: a
  package embeds it at build time, so the date is what a release pins.
- In a package file, entries for work whose version is not settled sit under
  their `###` sections at the top, above the newest `##` heading. Cutting the
  version puts the heading in above them.
- In the root file, the date heading at the top is unreleased while no
  `catalog-<date>` tag names it (`git tag --list 'catalog-*'`). Entries go
  under it. When the tag exists, open a new heading above it with today's
  date. Take the date from `date +%F`, never from memory.
- There is no `Unreleased` heading: it names a state rather than a change, and
  `tools/release-notes.sh` needs the number to find the section anyway.
- Sections, in this order, and only the ones with entries: `Added`, `Changed`,
  `Deprecated`, `Removed`, `Fixed`, `Security`. The commit type says which one:
  `feat` is `Added` (`Changed` when it reshapes something that existed), `fix`
  is `Fixed`, and `perf` and `refactor` are `Changed` when a caller can tell,
  nothing otherwise. `docs`, `test`, `build`, `ci` and `chore` earn no entry,
  unless one of them changed a device file: what the commit touched decides,
  not the type it declared.
- A bullet is one change, stated as a fact in the present tense. Lead with the
  public name (the item, the command, the file, the SKU), then what it does.
- **A bullet is two lines at most**, wrapped at 80 columns: about 150
  characters, or 24 words. Cut words until the fact fits, and keep the public
  name and the behavior: they are what the reader came for. A bullet that
  needs a third line is two changes, or it is one fact and a link.
- A breaking change opens with `**Breaking:**` and says what to do instead.
- An entry links to the doc that carries the detail rather than reproducing it.
- Wrap at 80 columns. English, plain, no selling.

## What an entry says

Write what exists and what it does. The reader is looking for what changed for
them, and everything on the page is something they can use.

- State behavior, not absence. "Enabling `ble` reports the mode as unavailable"
  (not "`ble` is not implemented").
- No status prose about what has not happened: nothing shipped, no
  implementation yet, nobody using it, not part of this release. A version with
  no entries has no heading; that is the whole statement.
- No apology, no hedging, no framing against a past shape of the code.
- Keep a caveat that is a real technical fact the reader must act on: a silent
  clamp, a value that is measured per unit, an error where a caller expects a
  value. Blunt is fine; state it as behavior.

### Write for the reader of the file

- `apps/studio/CHANGELOG.md` speaks to a user of the app. Name what the user
  sees and does. Do not list each icon, border, blur, radius or color.
- A package file speaks to a developer. Name the public item and what it
  does, not how the code does it.
- Leave out the mechanism: buffer sizes, float widths, internal thresholds,
  a third-party crate that overflowed. The commit message keeps it, and the
  doc of the feature keeps the rules a caller needs.
- A change that only a developer of this repository sees (`tauri dev`, a
  test helper, a build speed-up) gets no entry.
- One feature is one bullet, or a few. Do not give each control, field or
  shortcut of a feature its own bullet: name the feature and link its doc.

### The unreleased section describes the release, not the branch

The reader compares the last published version with the next one. The steps
between the two do not exist for them.

- A feature that no published version carries goes under `Added` only. A
  later change or fix to it edits that `Added` bullet. It never adds a
  `Changed` or `Fixed` bullet.
- `Changed` and `Fixed` name behavior that a published version has. Read the
  published sections of the file to decide.
- A bullet that a later change made false is rewritten, not followed by a
  second bullet that corrects it.

## Gather

Everything the entries are written from, in one pass:

```bash
git log main..HEAD --format='%h %s'   # types and scopes: section, and bump
git log main..HEAD --format='%B'      # bodies: what an entry is written from
git diff --name-only main...HEAD      # which committed files owe an entry
git status --short                    # and which new ones, not yet added
date +%F                              # the date a root heading carries
gh pr view --json number,title,body   # with --pr
```

An untracked file is part of the branch's work as much as a committed one: a
device file written this session owes its entry before it is added, not after.

A commit that does not parse as `<type>(<scope>)!: <summary>` predates the
convention or slipped past CI. Read it and place it by what it changed.

## Writing the entries

1. Group the commits by what a reader of that file would call one change. Two
   commits that fix and then refine the same thing are one entry; one commit
   that adds a capability and a device file is one entry per file.
2. Read the entries already at the top of the file. Most branches extend an
   existing list rather than starting one. Merge into it; do not append a second
   bullet on a subject already covered.
3. Clean every bullet you touch, and every bullet in the sections you write
   under: cut a bullet longer than two lines to the fact the reader acts on,
   and drop the filler, the second sentence that repeats the first and the
   framing against a past shape of the code. A bullet already inside the budget
   and already plain stays as it is.
4. Fold the unreleased section: merge a `Changed` or `Fixed` bullet about an
   unpublished feature into its `Added` bullet, or delete it. Then count the
   bullets. A section much longer than the published ones is a sign of branch
   history or mechanism left in.
5. Verify every name you write against the code: the item path, the feature
   flag, the CLI invocation, the config key. A changelog naming an item that
   does not exist is worse than no entry.
6. A device file change names the SKU, what changed, and whether the new
   behavior comes from a capture or from the documented layout. Never state a
   capability or a measurement the file does not carry.
7. An MSRV raise, a new cargo feature, a changed argument range and a renamed
   command each get their own entry: see `docs/versioning.md` for which bump
   they force.
8. `tools/release-notes.sh <pkg> <pkg>-vX.Y.Z` prints the section as the release
   will carry it. Run it when the branch bumps a version: it is what the release
   workflow runs, and it fails on a heading with no entries under it.
9. A branch that cuts a version also updates the `Version` column of the index
   table in the root file. The release history itself is the repository's
   releases page, built by the release workflow; no table in the repository
   repeats it.

## Cutting a version

Only where the arguments ask for it. Without that ask, write the entries, name
the bump the commit types imply, and leave every manifest alone.

A cut is four edits per package. The release workflow needs all four, because
`tools/release-notes.sh` fails where the tag, the manifest and the heading
disagree:

1. The `## [X.Y.Z] — YYYY-MM-DD` heading, above the entries at the top of that
   package's changelog. Take the date from `date +%F`.
2. The version in the manifest: `packages/rust/Cargo.toml` carries it twice,
   under `[package]` and under `[workspace.package]`;
   `packages/rust/crates/cli/Cargo.toml`, `packages/python/pyproject.toml` and
   `packages/node/package.json` carry it once.
3. Every pin on the version that moved. `crates/cli` depends on `govee-toolkit`
   by version, so a core bump raises that pin in the same commit.
4. The lock files: `cargo update --workspace --offline` in `packages/rust` and
   in `packages/python`. A core bump also moves the lock file of
   `apps/desktop/src-tauri`, which takes the crates by path: run
   `cargo metadata --format-version 1 --offline > /dev/null` there. It
   records the new local version and moves no other crate.

Settings in Studio shows the Studio, server, SDK and desktop versions. The
build reads the last three from the manifests above. Studio has no tag: cut
it when its changelog has entries above the newest heading, and a `server` or
`desktop` cut follows. The cut is the heading in `apps/studio/CHANGELOG.md`,
and the version in `apps/studio/package.json` and its lock file. The `server`
and `desktop` sections then open with "Carries Studio X.Y.Z", a link to that
changelog. Do not touch `VERSION` in `crates/server/src/studio.rs`: it is the
format of the settings, and it moves only with a row in `compat::TABLE`.

Studio and `desktop` carry one version number:

- A cut of one is a cut of the other, at the same number.
- The number is `YY.M.N`: the year and the month of the heading date, and
  `N` from 0 for the first cut of that month. The commit types give no bump
  (`docs/versioning.md#calendar-versioning`).
- A changelog with no entries for that number gets no heading. The manifest
  moves all the same.

`server` keeps its own number. `tools/release-notes.sh desktop` fails when
`apps/studio/package.json` and `apps/desktop/src-tauri/Cargo.toml` disagree.

A `node` cut also sets the version in `packages/node/Cargo.toml`, and in
`packages/node/binding.cjs`, which CI compares with a fresh `napi build`.

An `mcp` cut sets the version in `integrations/mcp/package.json` and its lock
file. The site reads the version of each package from its manifest when it
is built. Do not write a version in a page.

Then update the `Version` column of the index table in the root file, and run
`tools/release-notes.sh <pkg> <pkg>-vX.Y.Z` for every package that moved.

`release-notes.sh` reads the text and runs no code. The code reads the
version of the manifest (`CARGO_PKG_VERSION`, `compat::SERVER`), so a cut can
break a test. Run `tools/qa.sh -p <crate>` for every crate that moved, in
the Terminal panel, and fix a failure before the commit.

A version the manifest declares and no tag shipped is unreleased: `git tag
--list` is the check. Entries above such a heading belong in its section, not
under a new one, and a first version breaks nothing: state what the package
does, and drop the `**Breaking:**` framing and the `Fixed` bullets for code
that never shipped.

## Cutting a catalog

Every run does it when the `## Catalog` section has entries under a date
that no `catalog-<date>` tag names, also when the arguments name no package.
A run that cuts a rust version does it too, because `requires:` reads the
manifest version. A catalog entry with no cut is the omission that this
section prevents. The catalog version is the first date heading of the
`## Catalog` section, and a signed `catalog-<date>` tag publishes it
([`docs/catalog-updates.md`](../../docs/catalog-updates.md)).
A cut is three steps on the branch, and the tag after the merge.

### 1. The date

Set the unreleased heading at the top to `date +%F`. A bundle replaces the
catalog of a package only when its date is later than the date that the
package embeds. A tie goes to the embedded catalog. The date must therefore be
later than the date of every package release:

```bash
for t in $(git tag --list '*-v*' --sort=-creatordate | head -20); do git show "$t:CHANGELOG.md" | awk '/^## Catalog/{c=1} c&&/^### [0-9]/{print $2; exit}'; done | sort | tail -1
```

If that date is today, the cut waits for the next day. If the tag
`catalog-<today>` exists, the cut also waits: one date gives one release.

### 2. `requires:`

```bash
cargo run -p xtask -- requires
```

The task loads the catalog with each published `govee-toolkit` that reads a
bundle. It prints each file whose `requires:` is not the lowest value that
those builds need:

- A file that every published build loads gets no `requires:`. The task
  removes one that is not necessary.
- A file that a build refuses gets the next version, so that the build holds
  it back.
- A file that includes a held family is refused too, and gets the same value.
  `cargo test` checks that rule (`tests/requires.rs`).

Apply the values with `--write`, and read the diff. The task fails when the
last published build refuses a file and the manifest version is already
tagged. Then no build reads the file: cut a rust version first ("Cutting a
version"), and run the task again. A `requires:` that names the unreleased
crate version means that only users of that release get the file. Release
`rust-v<version>` before the catalog tag, or the file waits for it.

Each `requires:` that the task adds goes in a `Changed` bullet of the
catalog section: the file, and the build that it needs.

### 3. Check

Run `cargo test --test requires --test catalog_bundle` in `packages/rust`.
The commit and the merge stay with the person.

### The tag (`catalog --tag`)

Only on `main`, after the merge, with the working tree clean:

```bash
git switch main && git pull --ff-only
date=$(awk '/^## Catalog/{c=1} c&&/^### [0-9]/{print $2; exit}' CHANGELOG.md)
git tag -s "catalog-$date" -m "catalog-$date"
git push origin "catalog-$date"
```

Push the tag alone: a push of several tags starts no workflow.
`catalog-release.yml` waits for CI on the commit, then builds, signs and
publishes the bundle. Report the run with `gh run list --workflow
catalog-release.yml --limit 1`.

## With `--pr`

`gh pr view --json number,title,body` gives the number and what is there now.
Write the new body to a file and edit the pull request with it:

```bash
gh pr edit "$number" --title '...' --body-file /tmp/pr-body.md
```

The body describes the branch's result, not its route: what the code does now,
in the same plain register as the changelog, with the same rule against
describing what is absent. Drop anything the branch has since removed or
renamed. Prose paragraphs, one per subsystem, with a short list at the end for
what does not need a paragraph.

## Finish

Report the files touched and the entries added, as a list. Then the bump the
commit types imply, so the version is a reading rather than a guess: a `!` or a
`BREAKING CHANGE:` trailer is the breaking bump (the major one, and `0.x`
to `0.(x+1)` for `server`), a `feat` is the minor one, a `fix` or a `perf` the
patch. Name the highest one in the range and the commit that forces it.

Then the catalog cut: the date, the `requires:` that the task wrote, and
the test result. Name each `rust-v<version>` that must ship before the
catalog tag.

Do not tag, commit or push, and bump no manifest the arguments did not ask
for. `catalog --tag` is the one ask that tags and pushes, and it pushes that
tag alone.
