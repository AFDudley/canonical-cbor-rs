#!/usr/bin/env bash
set -euo pipefail

ROOT="$(CDPATH="" cd -- "$(dirname -- "$0")/.." && pwd)"
cd "$ROOT/lean"
lake exe emit-cbor --check ../src/codec.rs
