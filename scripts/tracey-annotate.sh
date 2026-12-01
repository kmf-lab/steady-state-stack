#!/usr/bin/env bash
# Insert Tracey `ss[...]` comments on Rust items and tests that have none.
# Bash and awk only: the project does not use Python (ADR 006).
#
# Usage (from any directory):
#   bash scripts/tracey-annotate.sh map [--dry-run] [--all-core | --cargo-cli | --file <path under core/src>]
#   bash scripts/tracey-annotate.sh tests
#
# map:   put `// ss[impl|related|verify <id>]` above each item with no ss comment in the
#        3 lines above it. The id comes from scripts/tracey-file-requirements.yaml.
#        With no option, only the files listed under `files:` in the YAML are changed.
# tests: put `// ss[verify <id>]` above each `#[test]` / `#[async_std::test]` that has
#        no verify comment on the line above. Rules come from `test_default_verify` and
#        `test_rules` in the YAML, then from scripts/tracey-legacy-test-rules.tsv.
set -euo pipefail
export LC_ALL=C

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CORE="${ROOT}/core/src"
CLI="${ROOT}/cargo-steady-state/src"
YAML="${ROOT}/scripts/tracey-file-requirements.yaml"
LEGACY="${ROOT}/scripts/tracey-legacy-test-rules.tsv"
TMPD="$(mktemp -d)"
trap 'rm -rf "${TMPD}"' EXIT
FLAT="${TMPD}/cfg.tsv"

# Flatten the YAML subset that the mapping file uses into tab-separated records:
#   K sect file            the file key exists
#   D key value            defaults: scalar
#   S sect file key value  per-file scalar (primary, verb, test_default_verify)
#   R sect file list substr id verb   one flow-map entry of test_rules or impl_patterns
flatten_yaml() {
  awk '
    function trim(s) { sub(/^[ \t]+/, "", s); sub(/[ \t]+$/, "", s); return s }
    function unq(s) { s = trim(s); if (s ~ /^".*"$/ || s ~ /^\047.*\047$/) s = substr(s, 2, length(s) - 2); return s }
    /^[ \t]*(#.*)?$/ { next }
    {
      match($0, /^ */); ind = RLENGTH; line = substr($0, ind + 1)
      k = line; sub(/:.*$/, "", k); v = line; sub(/^[^:]*:/, "", v); v = unq(v)
    }
    ind == 0 { sect = k; file = ""; next }
    ind == 2 { if (sect == "defaults") print "D\t" k "\t" v; else { file = k; print "K\t" sect "\t" file }; next }
    ind == 4 { lst = ""; if (v == "") lst = k; else print "S\t" sect "\t" file "\t" k "\t" v; next }
    ind == 6 && line ~ /^-[ \t]*\{/ {
      body = line; sub(/^-[ \t]*\{/, "", body); sub(/\}[ \t]*$/, "", body)
      n = split(body, parts, ","); s = ""; id = ""; vb = "impl"
      for (i = 1; i <= n; i++) {
        kk = parts[i]; sub(/:.*$/, "", kk); kk = trim(kk)
        vv = parts[i]; sub(/^[^:]*:/, "", vv); vv = unq(vv)
        if (kk == "substr") s = vv; else if (kk == "id") id = vv; else if (kk == "verb") vb = vv
      }
      print "R\t" sect "\t" file "\t" lst "\t" s "\t" id "\t" vb
    }
  ' "${YAML}"
}

# Sort by path parts (dir/x.rs before dir-x.rs), so the output order is stable.
sort_paths() { sed 's#/#\x01#g' | sort | sed 's#\x01#/#g'; }

# map_file PATH SECT REL MODE DRY  -> prints the count of added comments
# MODE: normal | build (core/build.rs) | cargo (cargo-steady-state/src)
map_file() {
  local path="$1" sect="$2" rel="$3" mode="$4" dry="$5" out="${TMPD}/out.rs" n
  n="$(awk -F'\t' -v sect="${sect}" -v rel="${rel}" -v mode="${mode}" -v out="${out}" '
    function has(s, t) { return t == "" ? 0 : index(s, t) > 0 }
    function extract_name(line,   kws, k, i, s) {
      if (match(line, /(^|[^A-Za-z0-9_])fn[ \t]+[A-Za-z0-9_]+/)) { s = substr(line, RSTART, RLENGTH); sub(/^.*fn[ \t]+/, "", s); return s }
      split("struct enum trait type mod", kws, " ")
      for (i = 1; i <= 5; i++) {
        k = kws[i]
        if (match(line, "(^|[^A-Za-z0-9_])" k "[ \t]+[A-Za-z0-9_]+")) { s = substr(line, RSTART, RLENGTH); sub("^.*" k "[ \t]+", "", s); return s }
      }
      if (index(line, "impl") > 0) return "impl"
      return ""
    }
    function is_item(line) {
      return line ~ /^[ \t]*((pub(\([^)]*\))?[ \t]+)?(async[ \t]+)?fn[ \t]+[A-Za-z0-9_]|(pub(\([^)]*\))?[ \t]+)?(struct|enum|trait|type|const|static)[ \t]+[A-Za-z0-9_]|(pub(\([^)]*\))?[ \t]+)?use[ \t]+[A-Za-z0-9_]|impl(<[^>]+>)?[ \t]+[A-Za-z0-9_]|mod[ \t]+[A-Za-z0-9_]|macro_rules![ \t]+[A-Za-z0-9_])/
    }
    function ss_near(   j) {
      for (j = no - 2; j <= no; j++) if (j >= 1 && O[j] ~ /^[ \t]*\/\/[ \t]*ss\[(impl|verify|depends|related)[ \t]/) return 1
      return 0
    }
    FNR == NR {
      if ($1 == "D") cfg[$2] = $3
      else if (mode == "build") { }
      else if ($1 == "K" && $2 == sect && $3 == rel) known = 1
      else if ($1 == "S" && $2 == sect && $3 == rel) cfg[$4] = $5
      else if ($1 == "R" && $2 == sect && $3 == rel) {
        if ($4 == "test_rules") { nt++; ts[nt] = $5; ti[nt] = $6 }
        else if ($4 == "impl_patterns") { np++; ps[np] = $5; pi[np] = $6; pv[np] = $7 }
      }
      next
    }
    { L[++nl] = $0 }
    END {
      if (mode == "build") { cfg["primary"] = "platform.ringbuf-pin"; cfg["verb"] = "impl" }
      if (mode == "cargo" && !known) cfg["primary"] = "tooling.cargo-driver-strings"
      if (cfg["primary"] == "") cfg["primary"] = (mode == "cargo") ? "tooling.cargo-driver-strings" : "philosophy.structural-hierarchy"
      verb = ("verb" in cfg) ? cfg["verb"] : "related"
      added = 0
      for (i = 1; i <= nl; i++) {
        line = L[i]
        if (is_item(line) && !ss_near()) {
          match(line, /^[ \t]*/); indent = substr(line, 1, RLENGTH)
          name = extract_name(line); is_test = 0
          if (index(line, "fn ") > 0)
            for (j = (i - 4 > 1 ? i - 4 : 1); j < i; j++) if (L[j] ~ /^[ \t]*#\[(test|async_std::test)\]/) is_test = 1
          v = ""; id = ""
          if (is_test) {
            v = "verify"
            for (r = 1; r <= nt && id == ""; r++) if (ts[r] == "" || has(name, ts[r])) id = ti[r]
            if (id == "" && cfg["test_default_verify"] != "") id = cfg["test_default_verify"]
            if (id == "") id = cfg["primary"]
          } else {
            for (r = 1; r <= np && id == ""; r++) if (has(name, ps[r])) { v = pv[r]; id = pi[r] }
            if (id == "") { v = verb; id = cfg["primary"] }
          }
          O[++no] = indent "// ss[" v " " id "]"; added++
        }
        O[++no] = line
      }
      for (i = 1; i <= no; i++) print O[i] > out
      close(out)
      print added
    }
  ' "${FLAT}" "${path}")"
  if [[ "${n}" -gt 0 && "${dry}" -eq 0 ]]; then
    [[ -n "$(tail -c1 "${path}")" ]] && truncate -s -1 "${out}"
    cat "${out}" > "${path}"
  fi
  echo "${n}"
}

cmd_map() {
  local dry=0 all=0 cargo=0 only="" n total=0 rel path
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --dry-run) dry=1 ;;
      --all-core) all=1 ;;
      --cargo-cli) cargo=1 ;;
      --file) only="$2"; shift ;;
      *) echo "unknown option: $1" >&2; exit 2 ;;
    esac
    shift
  done
  if [[ ${cargo} -eq 1 ]]; then
    while IFS= read -r path; do
      rel="${path#"${CLI}/"}"
      n="$(map_file "${path}" cargo_steady_state "${rel}" cargo "${dry}")"
      [[ "${n}" -gt 0 ]] && echo "cargo-steady-state/src/${rel}: +${n}"
    done < <(find "${CLI}" -name '*.rs' -type f | sort_paths)
    echo "Done cargo-cli"
    return
  fi
  local targets=()
  if [[ ${all} -eq 1 ]]; then
    mapfile -t targets < <(find "${CORE}" -name '*.rs' -type f | sort_paths)
    [[ -f "${ROOT}/core/build.rs" ]] && targets+=("${ROOT}/core/build.rs")
  elif [[ -n "${only}" ]]; then
    if [[ -f "${CORE}/${only}" ]]; then targets=("${CORE}/${only}")
    elif [[ -f "${ROOT}/core/${only}" ]]; then targets=("${ROOT}/core/${only}")
    else echo "Not found: ${only}" >&2; fi
  else
    while IFS= read -r rel; do
      [[ -f "${CORE}/${rel}" ]] && targets+=("${CORE}/${rel}")
    done < <(awk -F'\t' '$1 == "K" && $2 == "files" { print $3 }' "${FLAT}" | sort)
  fi
  for path in "${targets[@]}"; do
    if [[ "${path}" == "${ROOT}/core/build.rs" ]]; then
      rel="build.rs"; n="$(map_file "${path}" files "${rel}" build "${dry}")"
    else
      rel="${path#"${CORE}/"}"; n="$(map_file "${path}" files "${rel}" normal "${dry}")"
    fi
    if [[ "${n}" -gt 0 ]]; then echo "${rel}: +${n}"; total=$((total + n)); fi
  done
  echo "Total annotations: ${total}"
}

# Print "substr<TAB>id" test rules for one file suffix, without duplicates, in order.
test_rules_for() {
  awk -F'\t' -v suf="$1" '
    FNR == NR {
      if ($3 != suf) next
      if ($1 == "S" && $4 == "test_default_verify") tdv[$2] = $5
      if ($1 == "R" && $4 == "test_rules") { n[$2]++; s[$2, n[$2]] = $5; d[$2, n[$2]] = $6 }
      next
    }
    FNR == 1 && !done {
      # cargo_steady_state rules replace files rules for the same key (dict update order).
      sec = (n["cargo_steady_state"] > 0 || tdv["cargo_steady_state"] != "") ? "cargo_steady_state" : "files"
      if (tdv[sec] != "") emit("", tdv[sec])
      for (i = 1; i <= n[sec]; i++) emit(s[sec, i], d[sec, i])
      done = 1
    }
    /^#/ { next }
    $1 == suf { emit($2, $3) }
    function emit(a, b) { if (!((a SUBSEP b) in seen)) { seen[a SUBSEP b] = 1; print a "\t" b } }
  ' "${FLAT}" "${LEGACY}"
}

# test_file PATH RULES_FILE -> prints the count of added comments
test_file() {
  local path="$1" rules="$2" out="${TMPD}/out.rs" n
  n="$(awk -F'\t' -v out="${out}" '
    FNR == NR { nr++; rs[nr] = $1; ri[nr] = $2; next }
    { L[++nl] = $0 }
    END {
      added = 0; i = 1
      while (i <= nl) {
        line = L[i]
        if (line ~ /^[\t ]*#\[(test|async_std::test)\][ \t\r]*$/) {
          j = i + 1
          while (j <= nl && L[j] ~ /^[ \t\r]*$/) j++
          if (j <= nl && L[j] ~ /^[\t ]*(async[ \t]+)?fn[ \t]+[A-Za-z0-9_]/ && !(i > 1 && L[i - 1] ~ /^[\t ]*\/\/ ss\[verify [^]]+\]$/)) {
            name = L[j]; sub(/^[\t ]*(async[ \t]+)?fn[ \t]+/, "", name); match(name, /^[A-Za-z0-9_]+/); name = substr(name, 1, RLENGTH)
            id = ""
            for (r = 1; r <= nr && id == ""; r++) if (rs[r] == "" || index(name, rs[r]) > 0) id = ri[r]
            if (id != "") {
              match(line, /^[\t ]*/); indent = substr(line, 1, RLENGTH)
              attr = substr(line, RLENGTH + 1); sub(/[ \t\r]+$/, "", attr)
              O[++no] = indent "// ss[verify " id "]"; O[++no] = indent attr; O[++no] = L[j]
              added++; i = j + 1; continue
            }
          }
        }
        O[++no] = line; i++
      }
      for (k = 1; k <= no; k++) print O[k] > out
      close(out)
      print added
    }
  ' "${rules}" "${path}")"
  if [[ "${n}" -gt 0 ]]; then
    [[ -n "$(tail -c1 "${path}")" ]] && truncate -s -1 "${out}"
    cat "${out}" > "${path}"
  fi
  echo "${n}"
}

cmd_tests() {
  local total=0 suf base path n rules="${TMPD}/rules.tsv"
  while IFS= read -r suf; do
    test_rules_for "${suf}" > "${rules}"
    [[ -s "${rules}" ]] || continue
    for base in "${CORE}" "${CLI}"; do
      path="${base}/${suf}"
      [[ -f "${path}" ]] || continue
      n="$(test_file "${path}" "${rules}")"
      if [[ "${n}" -gt 0 ]]; then echo "${path#"${ROOT}/"}: +${n}"; total=$((total + n)); fi
    done
  done < <({ awk -F'\t' '($1 == "S" && $4 == "test_default_verify") || ($1 == "R" && $4 == "test_rules") { print $3 }' "${FLAT}"; grep -v '^#' "${LEGACY}" | cut -f1; } | sort -u)
  echo "Total: ${total}"
}

flatten_yaml > "${FLAT}"
case "${1:-}" in
  map) shift; cmd_map "$@" ;;
  tests) shift; cmd_tests "$@" ;;
  *) sed -n '2,14p' "${BASH_SOURCE[0]}" >&2; exit 2 ;;
esac
