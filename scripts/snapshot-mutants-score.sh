#!/usr/bin/env bash
# ss[impl verify.process.mutants]
# Copy cargo-mutants progress into the committed ledger and print kill-rate.
#
# Usage (from repository root):
#   bash scripts/snapshot-mutants-score.sh
#   SS_MUTANTS_FILE=dot_unify.rs bash scripts/snapshot-mutants-score.sh
#
# Reads mutants.out/ (gitignored). Writes docs/mutants/latest/ and refreshes
# the current-score block in docs/mutants.md.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${REPO_ROOT}"

OUT_DIR="${REPO_ROOT}/mutants.out"
LEDGER="${REPO_ROOT}/docs/mutants/latest"
DOC="${REPO_ROOT}/docs/mutants.md"
mkdir -p "${LEDGER}"

merge_unique_lists() {
  local live="$1"
  local kept="$2"
  touch "${live}" "${kept}"
  sort -u "${live}" "${kept}" | grep -v '^[[:space:]]*$' > "${kept}.merged" || true
  mv "${kept}.merged" "${kept}"
  cp "${kept}" "${live}"
}

# cargo-mutants rewrites caught.txt each run; union with the committed ledger first.
if [[ -f "${OUT_DIR}/caught.txt" || -f "${LEDGER}/caught.txt" ]]; then
  merge_unique_lists "${OUT_DIR}/caught.txt" "${LEDGER}/caught.txt"
fi
if [[ -f "${OUT_DIR}/timeout.txt" || -f "${LEDGER}/timeout.txt" ]]; then
  merge_unique_lists "${OUT_DIR}/timeout.txt" "${LEDGER}/timeout.txt"
fi
if [[ -f "${OUT_DIR}/unviable.txt" || -f "${LEDGER}/unviable.txt" ]]; then
  merge_unique_lists "${OUT_DIR}/unviable.txt" "${LEDGER}/unviable.txt"
fi
if [[ -f "${OUT_DIR}/missed.txt" ]]; then
  cp "${OUT_DIR}/missed.txt" "${LEDGER}/missed.txt"
fi

count_lines() {
  local path="$1"
  if [[ -f "${path}" ]]; then
    grep -cve '^[[:space:]]*$' "${path}" || true
  else
    echo 0
  fi
}

caught="$(count_lines "${OUT_DIR}/caught.txt")"
missed="$(count_lines "${OUT_DIR}/missed.txt")"
timeout="$(count_lines "${OUT_DIR}/timeout.txt")"
unviable="$(count_lines "${OUT_DIR}/unviable.txt")"

# File lists (merged with the ledger) are the campaign source of truth.
# outcomes.json is per-run and would shrink --iterate totals.
# Bash, awk and jq only (no Python on release hosts).

if ! command -v jq >/dev/null 2>&1; then
  echo "ERROR: jq is required (install the jq package)" >&2
  exit 1
fi

# JSON string literal for one value.
jstr() { jq -n --arg v "$1" '$v'; }

scored="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
git_sha="$(git rev-parse --short HEAD 2>/dev/null || echo unknown)"
crate_version="$(awk -F'"' '/^version[ \t]*=[ \t]*"/ { print $2; found = 1; exit } END { if (!found) print "unknown" }' core/Cargo.toml 2>/dev/null || echo unknown)"
file_label="${SS_MUTANTS_FILE:-examine_globs}"

denom=$((caught + timeout + missed))
if [[ "${denom}" -gt 0 ]]; then
  kill_json="$(awk -v k=$((caught + timeout)) -v d="${denom}" 'BEGIN { printf "%.1f", 100.0 * k / d }')"
  kill_rate="${kill_json}"
else
  kill_json="null"
  kill_rate="n/a"
fi

score_json="$(cat <<JSON
{
  "scored_at": $(jstr "${scored}"),
  "git_sha": $(jstr "${git_sha}"),
  "crate_version": $(jstr "${crate_version}"),
  "file": $(jstr "${file_label}"),
  "caught": ${caught},
  "missed": ${missed},
  "timeout": ${timeout},
  "unviable": ${unviable},
  "kill_rate_pct": ${kill_json},
  "formula": "(caught + timeout) / (caught + timeout + missed)"
}
JSON
)"
printf '%s\n' "${score_json}" > "${LEDGER}/score.json"
printf '%s\n' "${score_json}"

for f in caught.txt missed.txt timeout.txt unviable.txt outcomes.json; do
  if [[ -f "${OUT_DIR}/${f}" ]]; then
    cp "${OUT_DIR}/${f}" "${LEDGER}/${f}"
  elif [[ ! -f "${LEDGER}/${f}" ]]; then
    : > "${LEDGER}/${f}"
  fi
done

# Slim outcomes.json for git: keep counts + last 20 scenario names, drop logs.
if [[ -f "${OUT_DIR}/outcomes.json" ]]; then
  jq '{
    caught: .caught,
    missed: .missed,
    timeout: .timeout,
    unviable: .unviable,
    total_mutants: .total_mutants,
    success: .success,
    start_time: .start_time,
    end_time: .end_time,
    cargo_mutants_version: .cargo_mutants_version,
    recent_outcomes: [ (.outcomes // [])[-20:][] | { scenario: .scenario, summary: .summary } ]
  }' "${OUT_DIR}/outcomes.json" > "${LEDGER}/outcomes.json.tmp"
  mv "${LEDGER}/outcomes.json.tmp" "${LEDGER}/outcomes.json"
fi

if [[ -f "${DOC}" ]]; then
  if [[ "${kill_rate}" == "n/a" ]]; then kill_txt="n/a"; else kill_txt="${kill_rate}%"; fi
  row="| ${scored:0:10} | \`${git_sha}\` | ${file_label} | ${caught} | ${missed} | ${timeout} | ${unviable} | ${kill_txt} |"
  block="- **When:** ${scored}
- **git:** \`${git_sha}\`  **crate:** ${crate_version}  **file:** \`${file_label}\`
- **caught:** ${caught}  **missed:** ${missed}  **timeout:** ${timeout}  **unviable:** ${unviable}
- **kill-rate:** ${kill_txt}  (\`(caught + timeout) / (caught + timeout + missed)\`)
"
  # Replace the first CAMPAIGN_CURRENT block, then add the log row once.
  BLOCK="${block}" ROW="${row}" awk '
    BEGIN { block = ENVIRON["BLOCK"]; row = ENVIRON["ROW"] }
    { text = (NR == 1) ? $0 : text "\n" $0 }
    END {
      S = "<!-- CAMPAIGN_CURRENT_START -->"; E = "<!-- CAMPAIGN_CURRENT_END -->"; M = "<!-- CAMPAIGN_LOG_ROWS -->"
      s = index(text, S); e = (s > 0) ? index(substr(text, s), E) : 0
      if (s > 0 && e > 0) {
        text = substr(text, 1, s - 1) S "\n" block E substr(text, s + e - 1 + length(E))
      } else {
        print "WARNING: CAMPAIGN_CURRENT markers missing in docs/mutants.md" > "/dev/stderr"
      }
      m = index(text, M)
      if (m > 0 && index(text, row) == 0) text = substr(text, 1, m - 1 + length(M)) "\n" row substr(text, m + length(M))
      printf "%s\n", text
    }
  ' "${DOC}" > "${DOC}.tmp"
  mv "${DOC}.tmp" "${DOC}"
fi

echo "snapshot: kill-rate=${kill_rate}  ledger=${LEDGER}"
