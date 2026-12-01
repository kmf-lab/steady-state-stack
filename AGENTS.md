# Rules for agents and contributors

## No Python

Python is forbidden in this repository, always. Do not add `.py` files, Python shebangs, `python`/`python3`/`pip` calls, `requirements*.txt`, `pyproject.toml` or Python packages in Dockerfiles. Do not run Python on the project machines.

Use these instead:

- **Bash** (with awk, sed, jq) for scripts and gates.
- **Rust** for tools with heavy logic.
- **Julia** for math.
- **TypeScript** only when the owner approves it for one case.

`scripts/check-no-python.sh` enforces this rule. `pre-publish.sh` runs it. See ADR 006.
