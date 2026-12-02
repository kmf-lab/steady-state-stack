//! Behavior tests for Tracey `verify.process.*` and coverage-process rules.
//! These tests execute the scripts and tools, not only check that files exist.

use std::path::PathBuf;
use std::process::Command;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .to_path_buf()
}

fn output_ok(cmd: &mut Command, what: &str) -> std::process::Output {
    let output = cmd.output().unwrap_or_else(|e| panic!("{what}: {e}"));
    if !output.status.success() {
        panic!(
            "{what} failed (status {:?})\nstdout:\n{}\nstderr:\n{}",
            output.status.code(),
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    output
}

// ss[verify verify.process.nextest+2]
#[test]
fn nextest_runs_and_is_the_required_test_runner() {
    let root = repo_root();
    let ver = output_ok(
        Command::new("cargo").args(["nextest", "--version"]),
        "cargo nextest --version",
    );
    let text = String::from_utf8_lossy(&ver.stdout);
    assert!(
        text.contains("cargo-nextest"),
        "nextest version must print cargo-nextest, got: {text}"
    );

    let ci = std::fs::read_to_string(root.join(".github/workflows/rust.yml")).expect("rust.yml");
    assert!(
        ci.contains("cargo nextest run") && ci.contains("ci-unit"),
        "CI Gate A must run cargo nextest with the ci-unit profile"
    );
    let pre = std::fs::read_to_string(root.join("pre-publish.sh")).expect("pre-publish.sh");
    assert!(
        pre.contains("nextest"),
        "pre-publish.sh must run nextest"
    );
    let profile = std::fs::read_to_string(root.join(".config/nextest.toml")).expect("nextest.toml");
    assert!(
        profile.contains("ci-unit"),
        ".config/nextest.toml must define ci-unit"
    );
}

// ss[verify verify.process.proptest]
#[test]
fn proptest_support_configured() {
    let support = repo_root().join("core/src/proptest_support/mod.rs");
    assert!(support.is_file(), "proptest_support module must exist");
    let lib = std::fs::read_to_string(repo_root().join("core/src/lib.rs")).expect("lib.rs");
    assert!(
        lib.contains("macro_rules! ss_proptest"),
        "lib.rs must export ss_proptest! macro"
    );
    assert_eq!(
        steady_state::SS_PROPCASES, 2048,
        "SS_PROPCASES must be 2048"
    );
}

// ss[verify verify.process.llvm-cov+2]
#[test]
fn llvm_cov_tool_and_release_script_run() {
    let root = repo_root();
    let ver = output_ok(
        Command::new("cargo").args(["llvm-cov", "--version"]),
        "cargo llvm-cov --version",
    );
    let text = String::from_utf8_lossy(&ver.stdout);
    assert!(
        text.contains("cargo-llvm-cov"),
        "llvm-cov version must print cargo-llvm-cov, got: {text}"
    );
    let script = root.join("scripts/run-llvm-cov-release.sh");
    assert!(script.is_file(), "Gate B llvm-cov script must exist");
    let body = std::fs::read_to_string(&script).expect("script");
    assert!(
        body.contains("merged.lcov") && body.contains("lcov"),
        "release script must merge LCOV into merged.lcov"
    );
}

// ss[verify verify.process.tracey-gate+2]
#[test]
fn tracey_validate_passes_on_this_tree() {
    let root = repo_root();
    assert!(root.join("scripts/tracey-ci-validate.sh").is_file());
    assert!(root.join("scripts/tracey-unmapped-gate.sh").is_file());
    let output = output_ok(
        Command::new("tracey")
            .args(["query", "validate"])
            .current_dir(&root),
        "tracey query validate",
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("0 total error(s)") || stdout.contains("No validation errors"),
        "tracey validate must report 0 errors, got:\n{stdout}"
    );
}

// ss[verify verify.process.file-size+2]
#[test]
fn file_size_gate_enforces_hard_cap() {
    let root = repo_root();
    let script = root.join("scripts/check-file-size.sh");
    assert!(script.is_file());

    let ok = output_ok(
        Command::new("bash").arg(&script).current_dir(&root),
        "check-file-size.sh (repo hard cap)",
    );
    let msg = String::from_utf8_lossy(&ok.stdout);
    assert!(
        msg.contains("file-size check: ok"),
        "expected ok line, got: {msg}"
    );

    let fail = Command::new("bash")
        .arg(&script)
        .current_dir(&root)
        .env("FILE_SIZE_HARD", "1")
        .output()
        .expect("run file-size with HARD=1");
    assert!(
        !fail.status.success(),
        "FILE_SIZE_HARD=1 must fail on real core/src files"
    );
    let err = String::from_utf8_lossy(&fail.stderr);
    assert!(
        err.contains("hard cap 1"),
        "failure must mention the hard cap, got: {err}"
    );
}

// ss[verify platform.coverage-merge]
#[test]
fn coverage_merge_combines_feature_set_lcov_fixtures() {
    let root = repo_root();
    let script = std::fs::read_to_string(root.join("scripts/run-llvm-cov-release.sh"))
        .expect("llvm-cov release script");
    assert!(
        script.contains("cov_a.lcov")
            && script.contains("cov_b.lcov")
            && script.contains("cov_d.lcov")
            && script.contains("merged.lcov"),
        "release coverage must merge the same feature-set LCOV runs as pre-publish"
    );

    let dir = std::env::temp_dir().join(format!(
        "ss-lcov-merge-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let a = dir.join("a.lcov");
    let b = dir.join("b.lcov");
    let merged = dir.join("merged.lcov");
    std::fs::write(
        &a,
        "TN:\nSF:fixture.rs\nDA:1,1\nDA:2,0\nLF:2\nLH:1\nend_of_record\n",
    )
    .expect("write a");
    std::fs::write(
        &b,
        "TN:\nSF:fixture.rs\nDA:1,0\nDA:2,1\nLF:2\nLH:1\nend_of_record\n",
    )
    .expect("write b");
    output_ok(
        Command::new("lcov")
            .args([
                "--add-tracefile",
                a.to_str().unwrap(),
                "--add-tracefile",
                b.to_str().unwrap(),
                "-o",
                merged.to_str().unwrap(),
            ]),
        "lcov merge fixtures",
    );
    let out = std::fs::read_to_string(&merged).expect("merged lcov");
    assert!(
        out.contains("DA:1,1") && out.contains("DA:2,1"),
        "merged LCOV must combine hits from both feature-set runs, got:\n{out}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ss[verify verify.process.fuzz+2]
#[test]
fn fuzz_targets_exist_and_skip_flag_is_honored() {
    let root = repo_root();
    let script = root.join("scripts/run-fuzz.sh");
    assert!(script.is_file(), "scripts/run-fuzz.sh must exist");
    assert!(
        root.join("scripts/snapshot-fuzz-campaign.sh").is_file(),
        "scripts/snapshot-fuzz-campaign.sh must exist"
    );
    assert!(
        root.join("core/fuzz/Cargo.toml").is_file(),
        "core/fuzz/Cargo.toml must exist"
    );
    assert!(
        root.join("docs/fuzz.md").is_file(),
        "docs/fuzz.md must record the campaign"
    );
    assert!(
        root.join("docs/fuzz/latest/campaign.json").is_file(),
        "docs/fuzz/latest/campaign.json must exist"
    );
    for target in [
        "aeron_channel_uri",
        "fast_protocol_packed",
        "cgroup_quota",
        "pack_even_split",
        "pack_kruskal",
        "packed_vec",
    ] {
        let path = root
            .join("core/fuzz/fuzz_targets")
            .join(format!("{target}.rs"));
        assert!(path.is_file(), "missing fuzz target {}", path.display());
    }
    let skip = output_ok(
        Command::new("bash")
            .arg(&script)
            .current_dir(&root)
            .env("SS_SKIP_FUZZ", "1"),
        "run-fuzz.sh with SS_SKIP_FUZZ=1",
    );
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&skip.stdout),
        String::from_utf8_lossy(&skip.stderr)
    );
    assert!(
        text.contains("SS_SKIP_FUZZ=1"),
        "skip path must honor SS_SKIP_FUZZ=1, got: {text}"
    );
    let script_text =
        std::fs::read_to_string(root.join("scripts/run-fuzz.sh")).expect("run-fuzz.sh");
    assert!(
        script_text.contains("SS_FUZZ_SECONDS:=60"),
        "scored campaign default must be 60 seconds per target"
    );
}

// ss[verify verify.process.mutants]
#[test]
fn mutants_campaign_script_globs_and_ledger_exist() {
    let root = repo_root();
    assert!(
        root.join("scripts/run-mutants-iterate.sh").is_file(),
        "scripts/run-mutants-iterate.sh must exist"
    );
    assert!(
        root.join("scripts/snapshot-mutants-score.sh").is_file(),
        "scripts/snapshot-mutants-score.sh must exist"
    );
    assert!(
        root.join("docs/mutants.md").is_file(),
        "docs/mutants.md must record kill-rate"
    );
    let toml = std::fs::read_to_string(root.join("core/mutants.toml")).expect("core/mutants.toml");
    for glob in [
        "**/graph/liveliness.rs",
        "**/core_rx_stream.rs",
        "**/core_tx_stream.rs",
        "**/dot_unify.rs",
    ] {
        assert!(
            toml.contains(glob),
            "core/mutants.toml examine_globs must include {glob}"
        );
    }
    assert!(
        !toml.contains("graph_liveliness.rs"),
        "examine_globs must target graph/liveliness.rs, not the 8-line graph_liveliness.rs shim"
    );
}

// ss[verify platform.aeron-out-of-scope-coverage+2]
#[test]
fn gate_b_script_excludes_live_aeron_by_default() {
    let text = std::fs::read_to_string(repo_root().join("scripts/run-llvm-cov-release.sh"))
        .expect("llvm-cov script");
    assert!(
        text.contains("aeron_integration_suite") && text.contains("SS_AERON_GATE_C"),
        "Gate C live suite must be opt-in"
    );
    assert!(
        text.contains("Gate B complete (live Aeron suite excluded")
            || text.contains("no live aeron_integration_suite"),
        "Gate B must exclude the live Aeron suite by default"
    );
}
