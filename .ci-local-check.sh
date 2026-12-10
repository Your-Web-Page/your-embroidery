#!/usr/bin/env bash
# Local run of the checks that cover every change since the fork point.
set -uo pipefail
cd "$(dirname "$0")"
export CARGO_BUILD_JOBS=2

run() {
  local name="$1"; shift
  echo "===== $name ====="
  "$@"
  echo "EXIT[$name]=$?"
}

run build cargo build --workspace
run test cargo test --workspace
run wasm cargo check -p vectorcraft-web --target wasm32-unknown-unknown
echo "===== done ====="
