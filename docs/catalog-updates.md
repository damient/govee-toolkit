# Catalog updates

Each package embeds the device catalog of `devices/` at build time. A signed
catalog release can replace that catalog at run time, so a new device file
reaches the users without a release of each package.

## The catalog version

The catalog version is a date, `YYYY-MM-DD`. It is the first date heading of
the `## Catalog` section of [`../CHANGELOG.md`](../CHANGELOG.md).
`codec::CATALOG_VERSION` gives the version that a build embeds.

## What a program starts with

At start, the SDK reads the bundle in the cache folder
([`modes.md`](modes.md#where-the-files-are)):

- The SDK checks the signature of the bundle at each start.
- The bundle applies when its version is later than the embedded version. A
  tie goes to the embedded catalog.
- A bundle that fails the check leaves the embedded catalog in use. The SDK
  logs the reason, and `govee catalog status` shows it.
- `catalog.local_devices` applies after the bundle, as it applies after the
  embedded catalog.

A program reads the bundle once, at start. Restart the program after an update.

## Commands

| Command | What it does |
| ------- | ------------ |
| `govee catalog status` | Shows the version in use, its source, the embedded version and the files held back. |
| `govee catalog update` | Downloads the latest release, checks it, and keeps it if it is newer. |
| `govee catalog update --from <dir>` | Reads `catalog-bundle.json` and its `.minisig` from a folder. |
| `govee catalog reset` | Deletes the downloaded catalog. |

Every package on one computer reads the same cache folder. One update applies
to the CLI, Studio, `govee-dmx` and the bindings.

In Rust, `installed::load`, `installed::install` and `installed::reset` do the
same work. `installed::fetch` downloads, with the `catalog-update` feature.

## The bundle

`catalog-bundle.json` holds every file of `devices/`, `devices/families/`,
`devices/listed/` and `devices/music/`, with the version, the schema revision
and the layout revision. `catalog-bundle.json.minisig` is its
[minisign](https://jedisct1.github.io/minisign/) signature.

A build refuses a bundle in these conditions:

- The build carries no key: `packages/rust/catalog.pub` was empty.
- The signature does not match the key of the build.
- The layout or the schema revision is not the one that the build reads.
- A file uses a construct that the build cannot read.

A bundle that a build refuses for its schema, its layout or a construct needs a
release of the package. A device file that uses a new construct of the frame
language therefore still ships with a package release.

## A device file that needs a later build

A file that needs a later build declares it with `requires:` at its top
level, such as `requires: "1.21"`. Each file of `devices/`, `devices/families/`,
`devices/listed/` and `devices/music/` can carry it. The value is the
version of `govee-toolkit`, the Rust crate.

A build that is earlier than `requires:` holds the file back:

- If the build embeds a file with the same name, it uses its own copy.
- Else the build leaves the file out.
- The other files of the bundle apply.

`govee catalog status` lists each file that is held back. The embedded
catalog does not read `requires:`.

Set `requires:` when a file uses a key, a value or a construct of the frame
language that an earlier build does not read. The check of the build catches
a file without it:

- A key that the schema does not name fails the load. Every type of the
  executable schema refuses an unknown key.
- A value that the build does not know fails the load: a new argument type, a
  new role, a new construct of the frame language.
- A change to what an existing key means changes `schema_version`.

A file that fails the load makes the build refuse the whole bundle. The build
then keeps its embedded catalog, and `govee catalog status` gives the reason.

## Studio and the server

`govee-server` and the desktop app check for a catalog release 30 s after the
start, then once a day. When a newer catalog installs, the server applies it
at once:

- The server reloads the device files and the music effects.
- The server closes the SDK and starts it again. A scene that plays stops.

`catalog_updates` in `server.json` turns the daily check off. `GET
/api/catalog`, `PUT /api/catalog` and `POST /api/catalog/update` read the
state, switch the check and run a check now ([`server.md`](server.md#routes)).

## Node, Python and the MCP server

| Node | Python | What it does |
| ---- | ------ | ------------ |
| `catalogStatus()` | `catalog_status()` | The record of `govee catalog status --json`. |
| `updateCatalog()` | `await update_catalog()` | Downloads the latest release and installs it if it is newer. |
| `resetCatalog()` | `reset_catalog()` | Deletes the downloaded catalog. |
| `Catalog.installed()` | `Catalog.installed()` | The catalog in use. `Catalog.embedded()` stays the catalog of the build. |

A `Govee` reads the catalog when it starts. Start a new one after an update.

The MCP server gives the tools `catalog_status` and `update_catalog`. Its
catalog tools read the new catalog at once. Its control tools read it from
the next start of the SDK.

## Releasing a catalog

1. Merge the device files. The catalog section of `CHANGELOG.md` has a heading
   for the date, such as `### 2026-12-08`.
2. Push a signed tag that names that date:
   `git tag -s catalog-2026-12-08 -m catalog-2026-12-08`.
3. `catalog-release.yml` waits for CI on the tagged commit. Then it builds the
   bundle and signs it, and checks it with the CLI of the same commit.
4. The workflow attaches the bundle to the release of the tag and to the
   release `catalog-latest`. `govee catalog update` reads `catalog-latest`.

One date gives one catalog release. The next release takes a later date.

## The signing key

`cargo run -p xtask -- keygen <file>` makes a key pair:

- The public key replaces `packages/rust/catalog.pub`. Commit it. A build
  accepts the bundles of the key that it embeds.
- The secret key goes to `<file>`, which must be outside the repository. Store
  it in the secret `CATALOG_SIGNING_KEY` of the GitHub environment `catalog`,
  and in a password manager. Then delete the file.
- Restrict the environment `catalog` to the tags `catalog-*`.

A new key makes the bundles of the old key invalid for every build that
embeds the new key. A build that embeds the old key accepts no bundle of the new
key. Replace the key only if the secret key leaks.
