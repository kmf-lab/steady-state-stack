//! Behavior tests for Tracey `verify.process.*` and coverage-process rules.
//! These tests execute the scripts and tools, not only check that files exist.

use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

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

    const MAX_ATTEMPTS: u32 = 3;
    for attempt in 1..=MAX_ATTEMPTS {
        let output = Command::new("tracey")
            .args(["query", "validate"])
            .current_dir(&root)
            .output()
            .unwrap_or_else(|e| panic!("tracey query validate: {e}"));
        // tracey 1.3.0 gives its daemon 5s to start. When the start is slower (a loaded
        // machine), tracey query validate prints "Error getting status: Cancelled" and
        // still exits 0, so this case must be retried like a failed exit.
        let early_stdout = String::from_utf8_lossy(&output.stdout);
        let early_stderr = String::from_utf8_lossy(&output.stderr);
        let early_transient = early_stdout.contains("Error getting status: Cancelled")
            || early_stderr.contains("Error getting status: Cancelled")
            || early_stdout.contains("Daemon failed to start")
            || early_stderr.contains("Daemon failed to start");
        if early_transient && attempt < MAX_ATTEMPTS {
            std::thread::sleep(Duration::from_secs(2));
            continue;
        }
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(
                stdout.contains("0 total error(s)") || stdout.contains("No validation errors"),
                "tracey validate must report 0 errors, got:\n{stdout}"
            );
            break;
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let combined = format!("{stdout}{stderr}");
        let transient = combined.contains("Daemon failed to start")
            || combined.contains("Error getting status: Cancelled");
        if transient && attempt < MAX_ATTEMPTS {
            std::thread::sleep(Duration::from_secs(2));
            continue;
        }
        panic!(
            "tracey query validate failed (status {:?})\nstdout:\n{}\nstderr:\n{}",
            output.status.code(),
            stdout,
            stderr
        );
    }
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

// ss[verify verify.process.fuzz+4]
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
        "telemetry_host_port",
        "telemetry_http",
        "aeron_fragments",
        "rust_log_spec",
        "persistent_state",
    ] {
        let path = root
            .join("core/fuzz/fuzz_targets")
            .join(format!("{target}.rs"));
        assert!(path.is_file(), "missing fuzz target {}", path.display());
    }
    let dot_target = root.join("cargo-steady-state/fuzz/fuzz_targets/dot_project_model.rs");
    assert!(dot_target.is_file(), "missing fuzz target {}", dot_target.display());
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

/// A scratch copy of one repo script, with shim tools first on `PATH`.
/// Each shim appends its arguments to `calls.log` so the test can see what the script ran.
struct ScriptSandbox {
    dir: PathBuf,
}

impl ScriptSandbox {
    fn new(tag: &str, script: &str, shims: &[(&str, &str)]) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "ss-sandbox-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(dir.join("scripts")).expect("sandbox scripts dir");
        std::fs::create_dir_all(dir.join("bin")).expect("sandbox bin dir");
        std::fs::copy(repo_root().join("scripts").join(script), dir.join("scripts").join(script))
            .expect("copy script");
        for (name, body) in shims {
            let path = dir.join("bin").join(name);
            std::fs::write(&path, format!("#!/usr/bin/env bash\necho \"{name} $*\" >> \"$SANDBOX/calls.log\"\n{body}\n"))
                .expect("write shim");
            Command::new("chmod").arg("+x").arg(&path).status().expect("chmod shim");
        }
        ScriptSandbox { dir }
    }

    fn run(&self, script: &str, args: &[&str], env: &[(&str, &str)]) -> std::process::Output {
        let mut cmd = Command::new("bash");
        cmd.arg(self.dir.join("scripts").join(script))
            .args(args)
            .current_dir(&self.dir)
            .env("PATH", format!("{}:/usr/bin:/bin", self.dir.join("bin").display()))
            .env("SANDBOX", &self.dir)
            .env_remove("CARGO_TARGET_DIR")
            .env_remove("SS_AERON_GATE_C")
            .env_remove("SS_SKIP_MUTANTS");
        for (k, v) in env {
            cmd.env(k, v);
        }
        cmd.output().expect("run sandboxed script")
    }

    fn calls(&self) -> String {
        std::fs::read_to_string(self.dir.join("calls.log")).unwrap_or_default()
    }
}

impl Drop for ScriptSandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

const MUTANTS_SCRIPT: &str = "run-mutants-iterate.sh";

fn mutants_sandbox(cargo_body: &str) -> ScriptSandbox {
    let sb = ScriptSandbox::new(
        "mutants",
        MUTANTS_SCRIPT,
        &[("cargo-mutants", "exit 0"), ("cargo", cargo_body)],
    );
    std::fs::create_dir_all(sb.dir.join("core")).expect("core dir");
    std::fs::write(sb.dir.join("core/mutants.toml"), "examine_globs = [\"**/x.rs\"]\n").expect("toml");
    std::fs::create_dir_all(sb.dir.join("docs/mutants/latest")).expect("ledger dir");
    sb
}

// ss[verify verify.process.mutants]
#[test]
fn mutants_script_scopes_runs_and_fails_fast_on_a_survivor() {
    // Skip path: no cargo call at all.
    let sb = mutants_sandbox("exit 0");
    let out = sb.run(MUTANTS_SCRIPT, &[], &[("SS_SKIP_MUTANTS", "1")]);
    assert!(out.status.success(), "SS_SKIP_MUTANTS=1 must exit 0");
    assert!(sb.calls().is_empty(), "skip must not run cargo-mutants: {}", sb.calls());

    // Unknown argument: exit 1 before any run.
    let out = sb.run(MUTANTS_SCRIPT, &["--bogus"], &[]);
    assert_eq!(out.status.code(), Some(1));
    assert!(sb.calls().is_empty());

    // Default run: config examine_globs, --iterate, nextest; all caught gives exit 0.
    let out = sb.run(MUTANTS_SCRIPT, &[], &[("SS_MUTANTS_POLL_SECS", "1")]);
    assert!(out.status.success(), "clean run must exit 0: {}", String::from_utf8_lossy(&out.stderr));
    let calls = sb.calls();
    assert!(calls.contains("cargo mutants") && calls.contains("--config") && calls.contains("--iterate"),
        "default run must use the config globs and --iterate: {calls}");
    assert!(!calls.contains("--no-config"), "default run must not drop the config: {calls}");

    // One file: --no-config and --file **/<glob>.
    let sb = mutants_sandbox("exit 0");
    let out = sb.run(MUTANTS_SCRIPT, &["-f", "dot_unify.rs"], &[("SS_MUTANTS_POLL_SECS", "1")]);
    assert!(out.status.success());
    let calls = sb.calls();
    assert!(calls.contains("--no-config") && calls.contains("--file **/dot_unify.rs"), "{calls}");

    // A survivor: the shim writes missed.txt and keeps running; the script must stop it with exit 2.
    let sb = mutants_sandbox("mkdir -p \"$SANDBOX/mutants.out\"; echo 'src/x.rs:1: replace f -> 0' > \"$SANDBOX/mutants.out/missed.txt\"; sleep 30");
    let out = sb.run(MUTANTS_SCRIPT, &[], &[("SS_MUTANTS_POLL_SECS", "1")]);
    assert_eq!(out.status.code(), Some(2), "a survivor must fail fast with exit 2");
    assert!(String::from_utf8_lossy(&out.stderr).contains("FAIL-FAST"));
}

const COV_SCRIPT: &str = "run-llvm-cov-release.sh";

fn cov_sandbox() -> ScriptSandbox {
    // The cargo shim writes the file named by --output-path, as cargo llvm-cov does.
    ScriptSandbox::new(
        "llvm-cov",
        COV_SCRIPT,
        &[
            ("cargo-llvm-cov", "exit 0"),
            ("cargo", "while [ $# -gt 0 ]; do if [ \"$1\" = --output-path ]; then : > \"$2\"; fi; shift; done"),
            ("lcov", "while [ $# -gt 0 ]; do if [ \"$1\" = -o ]; then : > \"$2\"; fi; shift; done"),
            ("genhtml", "exit 0"),
        ],
    )
}

// ss[verify platform.aeron-out-of-scope-coverage+2]
#[test]
fn gate_b_runs_without_the_live_aeron_suite_unless_gate_c_is_set() {
    let sb = cov_sandbox();
    let out = sb.run(COV_SCRIPT, &[], &[]);
    assert!(out.status.success(), "Gate B must pass: {}", String::from_utf8_lossy(&out.stderr));
    let calls = sb.calls();
    let llvm_cov_runs = calls.lines().filter(|l| l.starts_with("cargo llvm-cov")).count();
    assert_eq!(llvm_cov_runs, 3, "Gate B must run passes A, B and D: {calls}");
    assert!(!calls.contains("aeron_integration_suite"), "Gate B must not run the live Aeron suite: {calls}");
    assert!(calls.contains("lcov") && calls.contains("-o merged.lcov"), "Gate B must merge LCOV: {calls}");
    assert!(sb.dir.join("merged.lcov").is_file());

    let sb = cov_sandbox();
    let out = sb.run(COV_SCRIPT, &[], &[("SS_AERON_GATE_C", "1")]);
    assert!(out.status.success());
    let calls = sb.calls();
    assert!(calls.contains("--test aeron_integration_suite"), "SS_AERON_GATE_C=1 must add the live suite: {calls}");
    assert_eq!(calls.lines().filter(|l| l.starts_with("cargo llvm-cov")).count(), 4);
}
