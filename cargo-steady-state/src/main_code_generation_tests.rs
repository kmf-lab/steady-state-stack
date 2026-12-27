//! Tests for `cargo-steady-state/src/main.rs` (module `code_generation_tests`).
//!
//! Why: ADR 000 rule 2 keeps test code out of the production file.
//! Invariant: this file is the body of `code_generation_tests`; `super` is the parent module.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::{env, fs};
// ss[related tooling.cargo-driver-strings]
use flexi_logger::{LogSpecBuilder, Logger};
use std::process::{Command, Stdio};
use std::str::FromStr;
// ss[related tooling.cargo-driver-strings]
use crate::process_dot_file;
use log::{error, info, trace, LevelFilter};

// ss[related tooling.cargo-driver-strings]
fn build_and_parse(
    test_name: &str,
    graph_dot: &str,
    clean: bool,
    show_logs: bool,
    live_test: bool,
) {
    if live_test {
        //this will require open ports and drive access so we do not always run it

        let level = "info";
        if let Ok(s) = LevelFilter::from_str(level) {
            let mut builder = LogSpecBuilder::new();
            builder.default(s); // Set the default level
            let log_spec = builder.build();
            //turn on for debug
            if show_logs {
                let result = Logger::with(log_spec)
                    .format(flexi_logger::colored_with_thread)
                    .start();
                match result {
                    Ok(_) => {
                        trace!("Logger initialized at level: {:?}", &level);
                    }
                    Err(e) => {
                        //just go one with the tests this happens from time to time due to what we are doing.
                        eprint!("Logger initialization failed: {:?}", e);
                    }
                }
            }
        } else {
            eprint!(
                "Warning: Logger initialization failed with bad level: {:?}. There will be no logging.",
                &level
            );
        }
        let ok = ensure_test_run_cwd();

        if ok {
            let current_dir = env::current_dir().expect("Failed to get current directory");
            println!("Current working directory is: {:?}", current_dir);
            if clean {
                //NOTE: must delete the unnamed1 folder if it exists
                if let Err(e) = fs::remove_dir_all(test_name) {
                    error!("Failed to remove test_run/{} directory: {}", test_name, e);
                } else {
                    info!("Removed test_run/{} directory", test_name);
                }
            }
            // write graph_dot into a temp file
            let dot_file = format!("{}.dot", test_name);
            fs::write(&dot_file, graph_dot).expect("Failed to write dot file");
            process_dot_file(&dot_file, test_name);
            // Generated template pins crates.io; use workspace `core` so tests work before publish.
            rewrite_generated_cargo_toml_for_local_core(test_name);

            println!(
                "____________________________________________________________-----------------------------------------------------------"
            );
            println!(
                "============================================================-----------------------------------------------------------"
            );
            #[cfg(not(windows))]
            do_cargo_build_of_generated_code(test_name);
            println!(
                "////////////////////////////////////////////////////////////-----------------------------------------------------------"
            );
            #[cfg(not(windows))]
            do_cargo_test_of_generated_code(test_name);

            let _ignore = fs::remove_file(&dot_file);
        }
    }
}

/// Point generated projects at the in-tree `core` crate (from `test_run/<name>/`, that is `../../../core`).
/// Keeps codegen integration tests green when the template version is not yet on crates.io.
// ss[related tooling.cargo-driver-strings]
fn rewrite_generated_cargo_toml_for_local_core(test_name: &str) {
    let cargo_toml = PathBuf::from(test_name).join("Cargo.toml");
    let content = fs::read_to_string(&cargo_toml)
        .unwrap_or_else(|e| panic!("Failed to read {}: {}", cargo_toml.display(), e));
    let mut rewritten = String::with_capacity(content.len() + 64);
    let mut replaced = false;
    for line in content.lines() {
        let trimmed = line.trim_start();
        if !replaced
            && trimmed.starts_with("steady_state")
            && trimmed.contains('=')
            && !trimmed.starts_with('#')
            && !trimmed.contains("path")
        {
            rewritten.push_str(r#"steady_state     = { path = "../../../core" }"#);
            rewritten.push('\n');
            replaced = true;
        } else {
            rewritten.push_str(line);
            rewritten.push('\n');
        }
    }
    assert!(
        replaced,
        "Expected a crates.io steady_state dep in {} to rewrite for local core",
        cargo_toml.display()
    );
    fs::write(&cargo_toml, rewritten)
        .unwrap_or_else(|e| panic!("Failed to write {}: {}", cargo_toml.display(), e));
}

static TEST_RUN_CWD_LOCK: Mutex<()> = Mutex::new(());
static SCCACHE_AVAILABLE: OnceLock<bool> = OnceLock::new();

// ss[related tooling.cargo-driver-strings]
fn ensure_test_run_cwd() -> bool {
    let _guard = TEST_RUN_CWD_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let current_dir = env::current_dir().expect("Failed to get current directory");
    if current_dir.ends_with("test_run") {
        return true;
    }
    if env::set_current_dir("test_run").is_ok() {
        return true;
    }
    let working_path = PathBuf::from("test_run");
    if let Err(e) = fs::create_dir_all(&working_path) {
        error!("Failed to create test_run directory: {}", e);
        panic!("Failed to create test_run directory: {}", e);
    }
    if let Err(e) = env::set_current_dir("test_run") {
        error!("Failed to change directory to test_run: {}", e);
        panic!("Failed to change directory to test_run: {}", e);
    }
    true
}

// ss[related tooling.cargo-driver-strings]
fn sccache_available() -> bool {
    *SCCACHE_AVAILABLE.get_or_init(|| {
        Command::new("sccache")
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    })
}
#[cfg(not(windows))]
// ss[related tooling.cargo-driver-strings]
fn do_cargo_build_of_generated_code(test_name: &str) {
    use colored::*;

    // Construct the absolute path to the directory containing Cargo.toml
    let build_me = PathBuf::from(test_name);
    let build_me_absolute = env::current_dir()
        .unwrap()
        .join(build_me)
        .canonicalize()
        .unwrap();

    // Choose the cargo command based on the platform //TODO: not yet working.
    let cargo_actor = if cfg!(windows) { "check" } else { "build" };

    // Execute the cargo command and capture its output
    let shared_target_dir = build_me_absolute
        .parent()
        .unwrap_or(&build_me_absolute)
        .join(".target");
    let mut cmd = Command::new("cargo");
    cmd.arg(cargo_actor) // Use "check" on Windows, "build" elsewhere
        .arg("--verbose") // Keep verbose output for detailed information
        .arg("--manifest-path")
        .arg(build_me_absolute.join("Cargo.toml").to_str().unwrap()) // Path to Cargo.toml
        .env("CARGO_TARGET_DIR", &shared_target_dir)
        .current_dir(build_me_absolute.clone()) // Set the working directory
        .stdout(Stdio::piped()) // Capture stdout instead of inheriting it
        .stderr(Stdio::piped()); // Capture stderr instead of inheriting it
    if sccache_available() {
        cmd.env("RUSTC_WRAPPER", "sccache");
    }
    let output = cmd
        .spawn()
        .expect("failed to execute process")
        .wait_with_output()
        .expect("failed to wait on child");

    // Print output for debugging regardless of success
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    println!("{} stdout for {}:\n{}", cargo_actor, test_name, stdout);
    eprintln!("{} stderr for {}:\n{}", cargo_actor, test_name, stderr);

    // Check if the command failed and handle accordingly
    if !output.status.success() {
        eprintln!(
            "{}",
            format!("{} failed for {}:", cargo_actor, test_name).red()
        );
        panic!("{} failed for {}", cargo_actor, test_name); // Panic after printing output
    } else {
        println!("{} succeeded for {}", cargo_actor, test_name);
    }
}

#[cfg(not(windows))]
// ss[related tooling.cargo-driver-strings]
fn do_cargo_test_of_generated_code(test_name: &str) {
    let build_me = PathBuf::from(test_name);
    let build_me_absolute = env::current_dir()
        .unwrap()
        .join(build_me)
        .canonicalize()
        .unwrap();
    ////
    let shared_target_dir = build_me_absolute
        .parent()
        .unwrap_or(&build_me_absolute)
        .join(".target");
    let mut cmd = Command::new("cargo");
    cmd.arg("test")
        .arg("--manifest-path")
        .arg(build_me_absolute.join("Cargo.toml").to_str().unwrap()) // Ensure this path points to your generated Cargo.toml
        .env("CARGO_TARGET_DIR", &shared_target_dir)
        .current_dir(build_me_absolute.clone())
        .stdout(Stdio::inherit()) // This line ensures that stdout from the command is printed directly to the terminal
        .stderr(Stdio::inherit()); // This line ensures that stderr is also printed directly to the terminal
    if sccache_available() {
        cmd.env("RUSTC_WRAPPER", "sccache");
    }
    let mut output_child = cmd.spawn().expect("failed to execute process");
    let output = output_child.wait().expect("failed to wait on child");

    assert!(output.success());
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_fizz_buzz_project() {
    let g = r#"
digraph PRODUCT {
    // Documentation node
    __SystemOverview [shape=box, label="This graph represents a FizzBuzz processing system for an educational video.\nActors produce numbers divisible by 3 and 5.\nA processor combines them into FizzBuzz messages.\nA console printer outputs summary statistics every 10 seconds.\nAn ErrorLogger captures any processing errors."];

    // Actors
    DivBy3Producer [label="Produces numbers divisible by 3\nmod::div_by_3_producer\nAtLeastEvery(1ms)"];
    DivBy5Producer [label="Produces numbers divisible by 5\nmod::div_by_5_producer\nAtLeastEvery(1ms)"];
    FizzBuzzProcessor [label="Generates Fizz, Buzz, and FizzBuzz records\nmod::fizz_buzz_processor\nOnEvent(numbers:1)"];
    ConsolePrinter [label="Prints summary counts to console\nmod::console_printer\nOnEvent(print_signal:1)"];
    TimerActor [label="Triggers printing every 10 seconds\nmod::timer_actor\nAtLeastEvery(10sec)"];
    ErrorLogger [label="Logs processing errors\nmod::error_logger\nOnEvent(errors:1)"];

    // Channels
    DivBy3Producer -> FizzBuzzProcessor [label="name::numbers <NumberMessage> >>TakeCopy #1000"];
    DivBy5Producer -> FizzBuzzProcessor [label="name::numbers <NumberMessage> >>TakeCopy #1000"];
    FizzBuzzProcessor -> ConsolePrinter [label="name::fizzbuzz_messages <FizzBuzzMessage> >>Take #10000"];
    TimerActor -> ConsolePrinter [label="name::print_signal <PrintSignal> >>Take #1"];
    FizzBuzzProcessor -> ErrorLogger [label="name::errors <ErrorMessage> >>Take #100"];


    // Union types and descriptions
    __NumberMessage [shape=box, label="NumberMessage is a union type for numbers from DivBy3Producer and DivBy5Producer.\nVariants: DivBy3Number, DivBy5Number."];
    __NumberMessage -> DivBy3Producer [style=dotted];
    __NumberMessage -> DivBy5Producer [style=dotted];
    __NumberMessage -> FizzBuzzProcessor [style=dotted];

    __FizzBuzzMessage [shape=box, label="FizzBuzzMessage contains 'Fizz', 'Buzz', or 'FizzBuzz' records.\nGenerated by FizzBuzzProcessor for ConsolePrinter."];
    __FizzBuzzMessage -> FizzBuzzProcessor [style=dotted];
    __FizzBuzzMessage -> ConsolePrinter [style=dotted];

    __ErrorMessage [shape=box, label="ErrorMessage captures any errors during processing.\nUsed by FizzBuzzProcessor to send to ErrorLogger."];
    __ErrorMessage -> FizzBuzzProcessor [style=dotted];
    __ErrorMessage -> ErrorLogger [style=dotted];
}
        "#;

    build_and_parse(
        "fizz_buzz",
        g,
        false,
        false,
        std::env::var("GITHUB_ACTIONS").is_err(),
    );
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_unnamed1_project() {
    let g = r#"
        digraph PRODUCT {
    ImapClient [label="IMAP Client\nConnects to IMAP server\nto fetch emails"];
    EmailFilter [label="Email Filter\nAnalyzes emails to determine spam"];
    SpamAssassin [label="SpamAssassin Integration\nOptionally uses SpamAssassin for detection"];
    EmailMover [label="Email Mover\nMoves spam emails to a designated folder"];
    ConfigLoader [label="Config Loader\nLoads configuration for IMAP and settings"];
    Logger [label="Logger\nLogs system activities for monitoring"];
    __TossOut [label="TossOut\nnothing here"];

    ConfigLoader -> IMAPClient [label="name::cfg <ServerDetails> Imap server details\nemail, password"];
    ImapClient -> EmailFilter [label="name::email <Email> Emails\nRaw email data"];
    EmailFilter -> SpamAssassin [label="name::content <EmailBody> Email content\nFor SpamAssassin analysis"];
    SpamAssassin -> EmailFilter [label="name::verdict <SpamScore> Spam verdict\nSpam or Ham"];
    EmailFilter -> EmailMover [label="name::spam <SpamBody> Spam emails\nIdentified spam messages"];
    EmailMover -> Logger [label="name::email_log <SuccessLog> Move operations\nSuccess or failure logs"];
    ImapClient -> Logger [label="name::con_log <Connections> Connection logs\nSuccess or failure"];
    EmailFilter -> Logger [label="name::filt_log Filtering logs\nProcessed emails and results"];

    edge [color=blue];
    node [style=filled, color=lightgrey];
}
        "#;

    build_and_parse(
        "unnamed1",
        g,
        false,
        false,
        std::env::var("GITHUB_ACTIONS").is_err(),
    );
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_pbft_model_drivers_before_write() {
    use super::build_driver_block;
    use crate::extract_details::extract_project_model;
    use crate::templates::ActorDriver;
    use dot_parser::{ast, canonical};
    let g = r#"
digraph PBFTDemo {
 Client [label="Initiates requests\nmod::client AtLeastEvery(5sec)"];
 Primary [label="Orders requests and initiates consensus\nmod::primary AtLeastEvery(2ms)&&OnEvent(original_request:1||feedback:1)"];
 Client -> Primary [label="name::original_request <TransactionRequest> >>PeekCopy #20"];
 Replica1 [label="Participates in consensus\nmod::replica OnEvent(pbft_message:1)&&AtMostEvery(1ms)"];
 Replica2 [label="Participates in consensus\nmod::replica OnEvent(pbft_message:1)&&AtMostEvery(1ms)"];
 Replica3 [label="Participates in consensus\nmod::replica OnEvent(pbft_message:1)&&AtMostEvery(1ms)"];
 Primary -> Replica1 [label="name::pbft_message <PbftMessage> >>PeekCopy #30"];
 Primary -> Replica2 [label="name::pbft_message <PbftMessage> >>PeekCopy #30"];
 Primary -> Replica3 [label="name::pbft_message <PbftMessage> >>PeekCopy #30"];
 Replica1 -> Primary [label="name::feedback <PbftFeedback> >>PeekCopy #10"];
 Replica2 -> Primary [label="name::feedback <PbftFeedback> >>PeekCopy #10"];
 Replica3 -> Primary [label="name::feedback <PbftFeedback> >>PeekCopy #10"];
}
"#;
    let path = std::env::temp_dir().join("css_pbft_driver_check.dot");
    std::fs::write(&path, g).unwrap();
    let ast = ast::Graph::from_file(path.to_str().unwrap()).expect("parse");
    let pm = extract_project_model("pbft_check", canonical::Graph::from(ast)).expect("model");
    let client = pm
        .actors
        .iter()
        .find(|a| a.display_name == "Client")
        .unwrap();
    assert!(
        matches!(client.driver.as_slice(), [ActorDriver::AtLeastEvery(d)] if d.as_millis() == 5000),
        "Client drivers: {:?}",
        client.driver
    );
    for a in pm.actors.iter().filter(|a| a.display_name == "Replica") {
        assert!(
            a.driver
                .iter()
                .any(|d| matches!(d, ActorDriver::AtMostEvery(_))),
            "Replica{:?} drivers: {:?}",
            a.display_suffix,
            a.driver
        );
        let block = build_driver_block(a);
        assert!(
            block.contains("wait_periodic"),
            "Replica emit missing periodic: {block}"
        );
        // This reduced graph has only Primary→Replica (girth 1) so bool wait_avail is correct.
        assert!(
            block.contains("wait_avail("),
            "Replica emit missing wait_avail: {block}"
        );
    }
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_pbft_project() {
    let g = r#"
digraph PBFTDemo {
     Client [label="Initiates requests\nmod::client AtLeastEvery(5sec)"];
     Primary [label="Orders requests and initiates consensus\nmod::primary AtLeastEvery(2ms)&&OnEvent(original_request:1||feedback:1)"];

     Client -> Primary [label="name::original_request <TransactionRequest> >>PeekCopy #20"];
     Replica1 [label="Participates in consensus\nmod::replica OnEvent(pbft_message:1)&&AtMostEvery(1ms)"];
     Replica2 [label="Participates in consensus\nmod::replica OnEvent(pbft_message:1)&&AtMostEvery(1ms)"];
     Replica3 [label="Participates in consensus\nmod::replica OnEvent(pbft_message:1)&&AtMostEvery(1ms)"];

     // Simplified PBFT message exchange using a single channel type
     Primary -> Replica1 [label="name::pbft_message <PbftMessage> >>PeekCopy #30"];
     Primary -> Replica2 [label="name::pbft_message <PbftMessage> >>PeekCopy #30"];
     Primary -> Replica3 [label="name::pbft_message <PbftMessage> >>PeekCopy #30"];

     // Feedback channels from Replicas back to the Primary
     Replica1 -> Primary [label="name::feedback <PbftFeedback> >>PeekCopy #10"];
     Replica2 -> Primary [label="name::feedback <PbftFeedback> >>PeekCopy #10"];
     Replica3 -> Primary [label="name::feedback <PbftFeedback> >>PeekCopy #10"];

     // Replica to Replica communication for prepare and commit phases
     Replica1 -> Replica2 [label="name::pbft_message <PbftMessage> >>PeekCopy #30"];
     Replica1 -> Replica3 [label="name::pbft_message <PbftMessage> >>PeekCopy #30"];

     Replica2 -> Replica1 [label="name::pbft_message <PbftMessage> >>PeekCopy #30"];
     Replica2 -> Replica3 [label="name::pbft_message <PbftMessage> >>PeekCopy #30"];

     Replica3 -> Replica1 [label="name::pbft_message <PbftMessage> >>PeekCopy #30"];
     Replica3 -> Replica2 [label="name::pbft_message <PbftMessage> >>PeekCopy #30"];

}

        "#;

    build_and_parse(
        "pbft_demo",
        g,
        false,
        true,
        std::env::var("GITHUB_ACTIONS").is_err(),
    );
}

// ss[verify tooling.cargo-driver-strings]
#[test]
fn test_circle_project() {
    let g = r#"
            digraph Circle {

            rankdir=TB;

            Handler1 [label="Does Work\nmod::handler\nAtLeastEvery(10ms) && OnEvent(token:1)"];
            Handler2 [label="Does Work\nmod::handler\nAtLeastEvery(10ms) && OnEvent(token:1)"];
            Handler3 [label="Does Work\nmod::handler\nAtLeastEvery(10ms) && OnEvent(token:1)"];
            __Token [label="Token is a ........"];

            Handler1 -> Handler2 [label="name::token <Token> >>PeekCopy #10"];
            Handler2 -> Handler3 [label="name::token <Token> >>PeekCopy #10"];
            Handler3 -> Handler1 [label="name::token <Token> >>PeekCopy #10"];
            Handler3 -> __Token [label="Circle go burr"];

            }
        "#;

    build_and_parse(
        "circle",
        g,
        false,
        true,
        std::env::var("GITHUB_ACTIONS").is_err(),
    );
}
