#!/usr/bin/env bash
# Fails when a source file grows past the limit of its language.
#
# No formatter enforces a file-length limit; this is a repository rule.
# Per-function size is covered separately by clippy::too_many_lines.

set -euo pipefail

RUST_LIMIT=${RUST_LIMIT:-400}
MCP_LIMIT=${MCP_LIMIT:-300}
STREAMDECK_LIMIT=${STREAMDECK_LIMIT:-300}
STUDIO_LIMIT=${STUDIO_LIMIT:-300}
root=$(cd "$(dirname "$0")/.." && pwd)

# One group, or every group when no argument is given.
group=${1:-all}
case $group in
all | rust | mcp | streamdeck | studio) ;;
*)
  echo "usage: $(basename "$0") [rust|mcp|streamdeck|studio]" >&2
  exit 2
  ;;
esac

status=0

# over <limit> <find arguments...>
over() {
  local limit=$1
  shift
  while read -r count path; do
    if [ "$count" -gt "$limit" ]; then
      echo "$path: $count lines, over the $limit-line limit"
      status=1
    fi
  done < <(cd "$root" && find "$@" -exec wc -l {} + |
    awk '$2 != "total" { print $1, $2 }')
}

if [ "$group" = all ] || [ "$group" = rust ]; then
  over "$RUST_LIMIT" packages/rust/src packages/rust/tests packages/rust/crates \
    packages/python/src packages/node/src \
    -name '*.rs' -not -path '*/target/*'
fi

if [ "$group" = all ] || [ "$group" = mcp ]; then
  over "$MCP_LIMIT" integrations/mcp/src integrations/mcp/scripts -name '*.ts'
fi

if [ "$group" = all ] || [ "$group" = streamdeck ]; then
  over "$STREAMDECK_LIMIT" integrations/streamdeck/src integrations/streamdeck/com.gvetk.studio.sdPlugin/ui \
    \( -name '*.ts' -o -name '*.js' -o -name '*.css' -o -name '*.html' \)
fi

if [ "$group" = all ] || [ "$group" = studio ]; then
  over "$STUDIO_LIMIT" apps/studio/build.ts apps/studio/dev.ts apps/studio/src \
    \( -name '*.ts' -o -name '*.css' -o -name '*.html' \)
fi

[ $status -eq 0 ] || echo "Split the file along its responsibilities; see CONTRIBUTING.md."
exit $status
