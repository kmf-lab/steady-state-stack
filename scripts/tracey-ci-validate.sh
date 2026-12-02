#!/usr/bin/env bash
# ss[verify verify.process.nextest]
# ss[verify verify.process.tracey-gate]
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
if command -v tracey >/dev/null 2>&1; then
  (cd "$ROOT" && tracey query validate)
else
  if [ "${SS_REQUIRE_TRACEY:-0}" = "1" ]; then
    echo "tracey CLI not installed and SS_REQUIRE_TRACEY=1. Next action: install tracey 1.3.0." >&2
    exit 1
  fi
  echo "tracey CLI not installed; skipping validate"
  exit 0
fi
