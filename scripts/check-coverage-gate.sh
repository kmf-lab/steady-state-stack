#!/usr/bin/env bash
# ss[verify verify.process.llvm-cov+2]
# Gate B coverage enforcement: full merged LCOV must meet region threshold (default 98%).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

MIN_REGION="${SS_COVERAGE_MIN_REGION:-98.0}"
MIN_LINE="${SS_COVERAGE_MIN_LINE:-98.0}"
LCOV="${SS_COVERAGE_LCOV:-merged.lcov}"

if [[ ! -f "$LCOV" ]]; then
  echo "Running llvm-cov release merge (no $LCOV)..." >&2
  bash scripts/run-llvm-cov-release.sh
fi

if [[ ! -f "$LCOV" ]]; then
  echo "ERROR: $LCOV not found after run-llvm-cov-release.sh" >&2
  exit 1
fi

if ! command -v lcov >/dev/null 2>&1; then
  echo "ERROR: lcov required for coverage gate (install lcov package)" >&2
  exit 1
fi

summary="$(lcov --summary "$LCOV" 2>&1)"
echo "$summary"

# LCOV files from llvm-cov hold line data only, so the region figure is the line figure.
region_pct="$(echo "$summary" | awk '/lines\.+:/{print $2}' | tr -d '%')"
line_pct="$(echo "$summary" | awk '/lines\.+:/{print $2}' | tr -d '%')"

echo "Region coverage: ${region_pct}% (min ${MIN_REGION}%)"
echo "Line coverage:   ${line_pct}% (min ${MIN_LINE}%)"

# check_min LABEL VALUE MIN — Bash/awk only (no Python on release hosts).
check_min() {
  awk -v k="$1" -v v="$2" -v m="$3" 'BEGIN {
    if (v + 1e-9 < m + 0) { printf "FAIL: %s %.2f%% < %s%%\n", k, v, m > "/dev/stderr"; exit 1 }
    printf "PASS: %s %.2f%% >= %s%%\n", k, v, m
  }'
}

fail=0
check_min region "$region_pct" "$MIN_REGION" || fail=1
check_min line "$line_pct" "$MIN_LINE" || fail=1

if [[ "$fail" -ne 0 ]]; then
  echo "Per-file offenders (lowest line %):" >&2
  lcov --list "$LCOV" 2>/dev/null | tail -n +2 | sort -t'|' -k2 -n | head -20 >&2 || true
  exit 1
fi

echo "Coverage gate passed."
