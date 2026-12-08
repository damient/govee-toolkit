#!/usr/bin/env bash
# Runs clippy on each transport alone: the library, the CLI and the server.
# Code that compiles with `--all-features` can fail with one feature alone.

set -euo pipefail

cd "$(dirname "$0")/../packages/rust"

status=0
for package in govee-toolkit govee-toolkit-cli govee-toolkit-server; do
  for feature in lan ble cloud; do
    echo "$package --features $feature"
    if ! cargo clippy -q -p "$package" --no-default-features --features "$feature" \
      --all-targets -- -D warnings; then
      status=1
    fi
  done
done
exit "$status"
