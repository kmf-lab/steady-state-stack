#!/usr/bin/env bash
# Fail when Python comes back into the repository. Policy: AGENTS.md and ADR 006.
# Checks tracked files only: *.py, Python project files, Python shebangs, and
# python/python3/pip commands in scripts, workflows and Dockerfiles.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

fail=0
files="$(git ls-files | grep -E '(\.py[cdw]?|(^|/)(requirements[^/]*\.txt|pyproject\.toml|setup\.py|setup\.cfg|Pipfile(\.lock)?|tox\.ini))$|(^|/)__pycache__/' || true)"
if [[ -n "${files}" ]]; then
  echo "Error: Python files are forbidden (AGENTS.md):"; echo "${files}"; fail=1
fi

shebangs="$(git ls-files -z | xargs -0 grep -lIE '^#!.*python' 2>/dev/null || true)"
if [[ -n "${shebangs}" ]]; then
  echo "Error: Python shebangs are forbidden (AGENTS.md):"; echo "${shebangs}"; fail=1
fi

calls="$(git ls-files -z -- '*.sh' '*.ps1' '*.yml' '*.yaml' '*Dockerfile*' 'Makefile' '*.mk' '*.toml' | xargs -0 grep -nIE '(^|[^A-Za-z0-9_-])(python[0-9.]*|pip[0-9]*)([[:space:]]|$)' 2>/dev/null | grep -v '^scripts/check-no-python\.sh:' || true)"
if [[ -n "${calls}" ]]; then
  echo "Error: python/pip commands are forbidden (AGENTS.md):"; echo "${calls}"; fail=1
fi

if [[ ${fail} -ne 0 ]]; then exit 1; fi
echo "Success: no Python in the repository."
