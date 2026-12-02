#!/usr/bin/env bash
# ss[impl verify.process.fuzz+4]
# Record a slim cargo-fuzz campaign ledger (0 crashes = pass).
#
# Usage (from repository root):
#   bash scripts/snapshot-fuzz-campaign.sh
#
# Reads core/fuzz/artifacts/ and cargo-steady-state/fuzz/artifacts/ (gitignored). Writes docs/fuzz/latest/campaign.json
# and refreshes the current-score block in docs/fuzz.md.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${REPO_ROOT}"

LEDGER="${REPO_ROOT}/docs/fuzz/latest"
DOC="${REPO_ROOT}/docs/fuzz.md"
ART="${REPO_ROOT}/core/fuzz/artifacts"
ART_CLI="${REPO_ROOT}/cargo-steady-state/fuzz/artifacts"
mkdir -p "${LEDGER}"

: "${SS_FUZZ_SECONDS:=60}"
: "${SS_FUZZ_TARGETS:=aeron_channel_uri fast_protocol_packed cgroup_quota pack_even_split pack_kruskal packed_vec telemetry_host_port telemetry_http aeron_fragments rust_log_spec persistent_state dot_project_model}"

count_crashes() {
  local dir total=0 n
  for dir in "${ART}" "${ART_CLI}"; do
    [[ -d "${dir}" ]] || continue
    n="$(find "${dir}" -type f \( -name 'crash-*' -o -name 'leak-*' -o -name 'timeout-*' -o -name 'oom-*' \) 2>/dev/null | wc -l | tr -d ' ')"
    total=$((total + n))
  done
  echo "${total}"
}

scored="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
git_sha="$(git rev-parse --short HEAD 2>/dev/null || echo unknown)"
crate_version="$(awk -F'"' '/^version[[:space:]]*=/{print $2; exit}' core/Cargo.toml 2>/dev/null)"
[[ -n "${crate_version}" ]] || crate_version="unknown"
crashes="$(count_crashes)"

if ! command -v jq >/dev/null 2>&1; then
  echo "ERROR: jq is required (no Python in this repository)." >&2
  exit 1
fi

# shellcheck disable=SC2086
jq -n \
  --arg scored "${scored}" \
  --arg sha "${git_sha}" \
  --arg ver "${crate_version}" \
  --argjson seconds "${SS_FUZZ_SECONDS}" \
  --argjson crashes "${crashes}" \
  --args \
  '{scored_at: $scored, git_sha: $sha, crate_version: $ver,
    seconds_per_target: $seconds, targets: $ARGS.positional,
    crashes: $crashes, formula: "0 crashes = pass"}' \
  ${SS_FUZZ_TARGETS} > "${LEDGER}/campaign.json"
cat "${LEDGER}/campaign.json"

if [[ -f "${DOC}" ]]; then
  ntargets="$(jq '.targets | length' "${LEDGER}/campaign.json")"
  block_file="$(mktemp)"
  {
    echo "<!-- CAMPAIGN_CURRENT_START -->"
    echo "- **When:** ${scored}"
    echo "- **git:** \`${git_sha}\`  **crate:** ${crate_version}"
    echo "- **seconds / target:** ${SS_FUZZ_SECONDS}  **targets:** ${ntargets}"
    echo "- **crashes:** ${crashes}  (\`0 crashes = pass\`)"
    echo "<!-- CAMPAIGN_CURRENT_END -->"
  } > "${block_file}"
  row="| ${scored:0:10} | \`${git_sha}\` | ${SS_FUZZ_SECONDS} | ${crashes} | ${ntargets} hang-safe targets; local/pre-publish |"
  if ! grep -q '<!-- CAMPAIGN_CURRENT_START -->' "${DOC}" || ! grep -q '<!-- CAMPAIGN_CURRENT_END -->' "${DOC}"; then
    echo "WARNING: CAMPAIGN_CURRENT markers missing in docs/fuzz.md" >&2
  fi
  tmp_doc="$(mktemp)"
  have_row=0
  grep -qF -- "${row}" "${DOC}" && have_row=1
  awk -v blockfile="${block_file}" -v row="${row}" -v have_row="${have_row}" '
    /<!-- CAMPAIGN_CURRENT_START -->/ { while ((getline l < blockfile) > 0) print l; skip=1; next }
    skip && /<!-- CAMPAIGN_CURRENT_END -->/ { skip=0; next }
    skip { next }
    { print }
    /<!-- CAMPAIGN_LOG_ROWS -->/ && !added { if (!have_row) print row; added=1 }
  ' "${DOC}" > "${tmp_doc}"
  cat "${tmp_doc}" > "${DOC}"
  rm -f "${tmp_doc}" "${block_file}"
fi

echo "snapshot: crashes=${crashes}  seconds=${SS_FUZZ_SECONDS}  ledger=${LEDGER}"
