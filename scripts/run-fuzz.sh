#!/usr/bin/env bash
# Bounded cargo-fuzz campaign for hang-safe parse/protocol/pack targets (V2V Fuzz B).
#
# Usage (from repository root):
#   bash scripts/run-fuzz.sh
#
# Optional environment:
#   SS_SKIP_FUZZ=1          Exit 0 without running (no nightly/clang, or release skip).
#   SS_FUZZ_SECONDS=60      libFuzzer -max_total_time per target (default 60).
#   SS_FUZZ_UNIT_TIMEOUT=30 libFuzzer -timeout per input in seconds (default 30). A slower input is a hang: it fails the run and leaves an artifact.
#                           Use 20 for a local smoke.
#   SS_FUZZ_TARGETS         Space-separated target list (default: all twelve; dot_project_model runs in cargo-steady-state/fuzz).
#
# Requires nightly Rust and clang (libFuzzer). Does not run on GitHub PRs.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${REPO_ROOT}"

if [[ "${SS_SKIP_FUZZ:-0}" == "1" ]]; then
  echo "SS_SKIP_FUZZ=1 — skipping cargo-fuzz campaign."
  exit 0
fi

: "${SS_FUZZ_SECONDS:=60}"
: "${SS_FUZZ_TARGETS:=aeron_channel_uri fast_protocol_packed cgroup_quota pack_even_split pack_kruskal packed_vec telemetry_host_port telemetry_http aeron_fragments rust_log_spec persistent_state dot_project_model}"

# Isolate from a shared CARGO_TARGET_DIR (cargo-fuzz owns this workspace).
export CARGO_TARGET_DIR="${REPO_ROOT}/core/fuzz/target"

if ! command -v rustup >/dev/null 2>&1; then
  echo "ERROR: rustup is required to run cargo +nightly fuzz." >&2
  echo "Set SS_SKIP_FUZZ=1 to skip this step." >&2
  exit 1
fi

if ! rustup toolchain list | grep -q '^nightly'; then
  echo "ERROR: nightly Rust toolchain is not installed (needed for cargo-fuzz / libFuzzer)." >&2
  echo "Install: rustup toolchain install nightly" >&2
  echo "Set SS_SKIP_FUZZ=1 to skip this step." >&2
  exit 1
fi

if ! command -v clang >/dev/null 2>&1 && ! command -v clang++ >/dev/null 2>&1; then
  echo "ERROR: clang is required to link libFuzzer." >&2
  echo "Install clang, or set SS_SKIP_FUZZ=1 to skip this step." >&2
  exit 1
fi

if ! command -v cargo-fuzz >/dev/null 2>&1; then
  echo "cargo-fuzz not found, installing..."
  cargo install cargo-fuzz --locked
fi

if [[ ! -f "${REPO_ROOT}/core/fuzz/Cargo.toml" ]]; then
  echo "ERROR: core/fuzz/Cargo.toml missing — cargo-fuzz crate not initialized." >&2
  exit 1
fi

echo "cargo-fuzz campaign: ${SS_FUZZ_SECONDS}s per target"
echo "targets: ${SS_FUZZ_TARGETS}"
echo "CARGO_TARGET_DIR=${CARGO_TARGET_DIR}"

fail=0
for target in ${SS_FUZZ_TARGETS}; do
  # The DOT reader fuzz crate lives beside the generator, not beside the core crate.
  if [[ "${target}" == "dot_project_model" ]]; then
    fuzz_dir="${REPO_ROOT}/cargo-steady-state"
  else
    fuzz_dir="${REPO_ROOT}/core"
  fi
  export CARGO_TARGET_DIR="${fuzz_dir}/fuzz/target"
  cd "${fuzz_dir}"
  echo "---------------------------------------------------------------------------------"
  echo "fuzz target: ${target}  (-max_total_time=${SS_FUZZ_SECONDS})"
  start_ns="$(date +%s%N)"
  if cargo +nightly fuzz run "${target}" -- -max_total_time="${SS_FUZZ_SECONDS}" -timeout="${SS_FUZZ_UNIT_TIMEOUT:-30}" -verbosity=0; then
    end_ns="$(date +%s%N)"
    elapsed_s="$(( (end_ns - start_ns) / 1000000000 ))"
    echo "PASS ${target}  (~${elapsed_s}s wall)"
  else
    echo "FAIL ${target}" >&2
    fail=1
  fi
done

if [[ "${fail}" -ne 0 ]]; then
  echo "cargo-fuzz campaign failed (see artifacts under core/fuzz/artifacts/)." >&2
  exit 1
fi

echo "cargo-fuzz campaign complete (0 crashes)."
