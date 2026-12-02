#!/bin/bash
# Fail the script when any command in a pipeline fails (e.g. nextest | tee).
set -o pipefail

# Removed niceness adjustment for faster execution.
# If system responsiveness is a concern, you can re-enable it:
# if [ "$NICENESS_SET" != "1" ]; then
#     export NICENESS_SET=1
#     sudo exec nice -n 10 "$0" "$@"
# fi

# Update dependencies and set Rust toolchain to stable
# Note: Consider running cargo update less frequently if dependencies don't change often
cargo update
rustup default stable
# A rustup directory override (for example nightly in kmf-lab) would otherwise
# ignore the default above. Fuzz still uses cargo +nightly, which wins over this.
export RUSTUP_TOOLCHAIN=stable

if sccache --version; then
  echo "USING sccache ---------------------------------------"
  export RUSTC_WRAPPER=sccache
fi


# Check for unwanted crates in a single cargo tree call to save time
# Tokio is allowed only behind `--features tokio` (current-thread reactor on OS threads).
unwanted_crates="actix rocket warp"
cargo_tree_output=$(cargo tree -p steady_state)
for crate in $unwanted_crates; do
    if echo "$cargo_tree_output" | grep -q "$crate"; then
        echo "Error: '$crate' crate found in the Cargo project."
        cargo tree -p steady_state | grep -B 15 "$crate"
        exit 1
    else
        echo "Success: No '$crate' crate found in the Cargo project."
    fi
done
if echo "$cargo_tree_output" | grep -q "tokio"; then
    echo "Error: 'tokio' crate found in the default (no tokio feature) cargo tree."
    cargo tree -p steady_state | grep -B 15 tokio
    exit 1
else
    echo "Success: No tokio in default cargo tree."
fi
if ! cargo tree -p steady_state --features tokio | grep -q tokio; then
    echo "Error: enabling --features tokio did not pull in tokio."
    exit 1
else
    echo "Success: --features tokio pulls in tokio."
fi
# Python is forbidden in this repository (AGENTS.md, ADR 006).
bash scripts/check-no-python.sh || exit 1

# Run tests with optimized threads
# Adjust RUST_TEST_THREADS based on your system's core count for optimal performance (e.g., number of physical cores)
#RUST_BACKTRACE=full RUST_LOG=debug RUST_TEST_THREADS=4 cargo test --workspace --tests -- --nocapture --show-output | tee cargo_test.txt
#exit_code=$?
#if [ $exit_code -ne 0 ]; then
#    echo "Tests failed with exit code $exit_code"
#    exit $exit_code
#fi
# Ensure cargo-nextest is installed
if ! command -v cargo-nextest &> /dev/null; then
    echo "cargo-nextest not found, installing..."
    cargo install cargo-nextest
fi

# Run tests with cargo-nextest, optimizing threads automatically
# RUST_TEST_THREADS is not needed as nextest manages parallelism itself
# Use --test-threads to manually override if desired (e.g., --test-threads=4)
# Gate A: unit + examples; live Aeron binaries excluded (see .config/nextest.toml + SS_AERON_GATE_C guard).
# Do NOT add SS_AERON_GATE_C=1 here — that runs the 15+ minute driver suite.
RUST_BACKTRACE=1 RUST_LOG=warn cargo nextest run --workspace --profile ci-unit --examples --tests 2>&1 | tee cargo_test.txt
exit_code=$?
if [ $exit_code -ne 0 ]; then
    echo "Tests failed with exit code $exit_code"
    exit $exit_code
fi
# Lambda SIGTERM handler (Unix). Default nextest does not enable the lambda feature.
RUST_BACKTRACE=1 cargo nextest run -p steady_state --lib --features lambda --profile ci-unit lambda_sigterm 2>&1 | tee cargo_test_lambda_sigterm.txt
exit_code=$?

if [ $exit_code -ne 0 ]; then
    echo "Tests failed with exit code $exit_code"
    exit $exit_code
fi
echo "====================================================================================================================="
echo "============ success all tests ran well ============================================================================="
echo "====================================================================================================================="

echo "---------------------------------------------------------------------------------"
echo "------------ bounded cargo-fuzz (hang-safe parse/pack/protocol) — scripts/run-fuzz.sh -----------"
echo "---------------------------------------------------------------------------------"
echo "Default 60s/target. Smoke: SS_FUZZ_SECONDS=20. Skip with SS_SKIP_FUZZ=1 if nightly Rust or clang is unavailable."
bash scripts/run-fuzz.sh
exit_code=$?
if [ $exit_code -ne 0 ]; then
    echo "cargo-fuzz campaign failed with exit code $exit_code"
    exit $exit_code
fi

echo "---------------------------------------------------------------------------------"
echo "------------ scoped cargo-mutants — scripts/run-mutants-iterate.sh ---------------"
echo "---------------------------------------------------------------------------------"
echo "Stage-1 modules from core/mutants.toml examine_globs. Set SS_MUTANTS_FILE=<file> for one file."
echo "Skip with SS_SKIP_MUTANTS=1 if cargo-mutants is unavailable."
if [ -n "${SS_MUTANTS_FILE:-}" ]; then
    bash scripts/run-mutants-iterate.sh -f "${SS_MUTANTS_FILE}"
else
    bash scripts/run-mutants-iterate.sh
fi
exit_code=$?
if [ $exit_code -ne 0 ]; then
    echo "cargo-mutants campaign failed with exit code $exit_code"
    exit $exit_code
fi

# Build the workspace in offline mode, skipping tests and examples if not needed
# If tests and examples are required for release, add --tests --examples back
RUST_BACKTRACE=1 cargo build --offline --workspace 2>&1 | tee cargo_build.txt
exit_code=$?
if [ $exit_code -ne 0 ]; then
    echo "Build failed with exit code $exit_code"
    exit $exit_code
fi

# Build release version
# Adjust -j flag to match your CPU's core count for faster compilation (e.g., -j 8 for 8 cores)
RUST_BACKTRACE=1 cargo build --release --workspace --examples --tests -j 12 2>&1 | tee cargo_build_release.txt
exit_code=$?
if [ $exit_code -ne 0 ]; then
    echo "Release build failed with exit code $exit_code"
    exit $exit_code
fi

# Build documentation like on docs.rs server
# Consider running this only when documentation changes to save time
cd core
RUSTDOCFLAGS="--cfg=docsrs" cargo rustdoc 2>&1 | tee ../cargo_rustdoc.txt
exit_code=$?
if [ $exit_code -ne 0 ]; then
    echo "Docs build failed with exit code $exit_code"
    exit $exit_code
fi
cd ..

# Optional: List directory structure excluding target
# tree -I 'target'

# Run cargo outdated and audit
# Consider running these periodically rather than before every release to save time
cargo install cargo-outdated
echo "cargo outdated"
# rustls-ffi 0.15.7 pins rustls =0.23.46. cargo outdated rewrites the rustls floor to 0.23.47 and then fails to resolve.
cargo outdated --exclude rustls 2>&1 | tee cargo_outdated.txt

if ! command -v cargo-audit &> /dev/null; then
    echo "cargo-audit not found, installing..."
    cargo +stable install cargo-audit --locked
fi
echo "cargo audit"
# cargo-audit >= 0.22 is required to parse CVSS 4.0 advisories in advisory-db.
cargo +stable audit | tee cargo_audit.txt
exit_code=$?
if [ $exit_code -ne 0 ]; then
    echo "cargo audit failed with exit code $exit_code"
    echo "If the advisory DB fails to parse (e.g. CVSS 4.0), upgrade: cargo install cargo-audit"
    exit $exit_code
fi

# Install current cargo-steady-state
# Ensure this is necessary for your release process
echo "install current cargo-steady-state"
cargo install --path cargo-steady-state

echo "---------------------------------------------------------------------------------"
echo "------------------------    compute coverage please wait ------------------------"
echo "---------------------------------------------------------------------------------"
# Optional: Run coverage and statistics
# These can be skipped or run separately to save time
#
# Coverage policy (release interpretation):
# - Merged LCOV from the two runs below is the meaningful total; do not compare to a single
#   default-feature `cargo llvm-cov` run in isolation.
# - Aeron / aqueduct / media-driver paths stay thin unless CI runs with a real Aeron Media Driver;
#   do not gate releases on those modules reaching high % without that setup (see CHANGELOG
#   "Coverage (pre-release scope)").
# Gate B guard: fail if this script is ever invoked with `--tests` / live Aeron suite flags.
# Do not pass those flags here — that would make the guard fail the release run.
bash scripts/guard-llvm-cov-scope.sh
bash scripts/run-llvm-cov-release.sh 2>&1 | tee cargo_llvm_cov.txt
exit_code=$?
if [ $exit_code -ne 0 ]; then
    echo "Coverage tests failed with exit code $exit_code"
    exit $exit_code
fi

# Warning gate. Each count MUST be 0 before publish.
# cargo writes compiler warnings to stderr. The tee lines above use 2>&1, so the files hold them.
echo "---------------------------------------------------------------------------------"
echo "------------------------    warning summary    ----------------------------------"
echo "---------------------------------------------------------------------------------"
warn_files="cargo_build.txt cargo_build_release.txt cargo_test.txt cargo_test_lambda_sigterm.txt cargo_rustdoc.txt cargo_llvm_cov.txt"
# shellcheck disable=SC2086
deprecated_count=$(cat $warn_files 2>/dev/null | grep -c "use of deprecated")
# shellcheck disable=SC2086
overfill_count=$(cat $warn_files 2>/dev/null | grep -c "test data is larger than")
echo "rustc 'use of deprecated' warnings: $deprecated_count"
echo "testing_send_all overfill warnings:  $overfill_count"
if [ "$deprecated_count" -ne 0 ] || [ "$overfill_count" -ne 0 ]; then
    echo "Warning gate failed. Fix the warnings above before publish."
    exit 1
fi



# cargo llvm-cov nextest --no-default-features -F telemetry_server_builtin,core_affinity,core_display,prometheus_metrics
#echo "To generate coverage report: cargo llvm-cov --html --output-dir coverage/"

echo "cargo tree"
tokei | tee cargo_tokei.txt

# Final confirmation message
echo "Confirm that warnings you do not want published have been removed"
echo "If this is confirmed by successful GitHub build !!, you may now run: cargo publish"

# cargo install sccache
# export RUSTC_WRAPPER=sccache
#[build]
#rustc-wrapper = "sccache"

# sudo apt install mold
# export RUSTFLAGS="-C link-arg=-fuse-ld=mold"
#[target.x86_64-unknown-linux-gnu]
#linker = "mold"

# cargo install cargo-nextest
# cargo nextest run
