#!/usr/bin/env bash
# Reads the changed paths of a pull request on stdin, one per line, and prints
# one `<zone>=true|false` line per CI zone, for $GITHUB_OUTPUT.

set -euo pipefail

core=false python=false node=false mcp=false streamdeck=false docs=false apps=false deps=false

while IFS= read -r path; do
  # cargo-deny reads the manifests, the lock files and its own policy.
  case $path in
  *Cargo.toml | *Cargo.lock | packages/rust/deny.toml) deps=true ;;
  esac
  case $path in
  # A changelog ships in a release note and is checked by no build.
  CHANGELOG.md | */CHANGELOG.md) ;;
  # The desktop app builds on the server crate.
  packages/rust/crates/server/*) core=true apps=true ;;
  # Every package embeds devices/ and builds on the core.
  packages/rust/* | devices/* | tests/*) core=true ;;
  # The plugin draws its keys from the icons and the whites of Studio.
  apps/studio/src/components/icon/* | apps/studio/src/components/light/white.ts | apps/studio/src/core/math.ts) apps=true streamdeck=true ;;
  apps/*) apps=true ;;
  # `xtask api` joins the Python and Node signatures for the MCP server.
  packages/python/*) python=true mcp=true ;;
  # The Python job lints these with ruff.
  tools/*.py) python=true ;;
  packages/node/*) node=true mcp=true ;;
  integrations/streamdeck/* | tools/qa-streamdeck.sh) streamdeck=true ;;
  tools/lib/*) mcp=true streamdeck=true ;;
  integrations/mcp/* | tools/qa-mcp.sh) mcp=true ;;
  # A test of the server runs the examples of docs/stage.md.
  docs/stage.md) docs=true mcp=true core=true apps=true ;;
  # The MCP server ships docs/ and serves it through `read_doc`.
  docs/*) docs=true mcp=true ;;
  tools/ci-changes.sh) core=true python=true node=true mcp=true streamdeck=true docs=true apps=true deps=true ;;
  # The jobs that always run cover these.
  social/* | tools/*.sh | tools/locales.mjs | tools/README.md) ;;
  *.md | LICENSE | typos.toml | .github/dependabot.yml) ;;
  .github/workflows/pr.yml | .github/workflows/*-release.yml) ;;
  *) core=true python=true node=true mcp=true streamdeck=true docs=true apps=true deps=true ;;
  esac
done

printf '%s\n' "core=$core" "python=$python" "node=$node" "mcp=$mcp" "streamdeck=$streamdeck" "docs=$docs" \
  "apps=$apps" "deps=$deps"
