#!/usr/bin/env bash
# Runs the checks of integrations/streamdeck. Install the dependencies first:
# `npm ci`.

set -uo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
streamdeck="$root/integrations/streamdeck"

# shellcheck source=SCRIPTDIR/lib/qa.sh
. "$root/tools/lib/qa.sh"
qa_init govee-qa-streamdeck "${1:-}"

check() {
  local name=$1
  shift
  check_in "$streamdeck" "$name" "$@"
}

node_checks=("streamdeck build" "streamdeck types" "streamdeck lint" "streamdeck manifest" "streamdeck tests")

if ! have node; then
  for name in "${node_checks[@]}"; do skip "$name" "install Node.js 24 or newer"; done
elif [ ! -d "$streamdeck/node_modules" ]; then
  for name in "${node_checks[@]}"; do skip "$name" "npm ci --prefix integrations/streamdeck"; done
else
  # The manifest check and the tests read the bundle.
  check "streamdeck build" npm run --silent build
  check "streamdeck types" npm run --silent lint:types
  check "streamdeck lint" npm run --silent lint:js
  check "streamdeck manifest" npm run --silent validate
  check "streamdeck tests" npm test
fi

check "file length" "$root/tools/check-file-length.sh" streamdeck

qa_summary
