//! Compiles and exercises the sample code from `docs/getting_started.md`.
//!
//! `getting_started/guide.rs` is a verbatim copy of the guide's `rust` blocks.
//! When you edit one, copy the same change into the other.

// The guide's `main` starts a production graph for 30 seconds, so it is only compiled here.
#![allow(dead_code)]

include!("getting_started/guide.rs");

const GUIDE: &str = include_str!("../../docs/getting_started.md");
const GUIDE_CODE: &str = include_str!("getting_started/guide.rs");

/// Returns the contents of every ```rust block, joined by a blank line.
fn rust_blocks(markdown: &str) -> String {
    let mut blocks = Vec::new();
    let mut current: Option<Vec<&str>> = None;
    for line in markdown.lines() {
        match current.as_mut() {
            Some(lines) if line == "```" => {
                blocks.push(lines.join("\n"));
                current = None;
            }
            Some(lines) => lines.push(line),
            None if line == "```rust" => current = Some(Vec::new()),
            None => {}
        }
    }
    blocks.join("\n\n")
}

// ss[verify actor.run-dispatcher]
// ss[verify actor.lock-first.channels]
#[test]
fn compiled_code_matches_getting_started_guide() {
    let documented = rust_blocks(GUIDE);
    let compiled = GUIDE_CODE.lines().collect::<Vec<_>>().join("\n");
    assert!(
        !documented.is_empty(),
        "no rust blocks in docs/getting_started.md"
    );
    assert_eq!(
        documented, compiled,
        "docs/getting_started.md and core/tests/getting_started/guide.rs differ"
    );
}

// ss[verify actor.internal-behavior-logic]
// ss[verify testing.internal-behavior-direct]
// ss[verify graph.request-shutdown]
#[test]
fn getting_started_behavior_uppercases_and_shuts_down() -> Result<(), Box<dyn Error>> {
    let mut graph = GraphBuilder::for_testing().build(());
    let (input_tx, input_rx) = graph.channel_builder().build_channel::<Greeting>();
    let (output_tx, output_rx) = graph.channel_builder().build_channel::<Greeting>();

    graph.actor_builder().with_name("greeter").build(
        move |context| internal_behavior(context, input_rx.clone(), output_tx.clone()),
        ScheduleAs::SoloAct,
    );

    graph.start();
    input_tx.testing_send_all(vec![Greeting("hello".into())], true);
    graph.request_shutdown();
    graph.block_until_stopped(Duration::from_secs(5))?;

    assert_eq!(output_rx.testing_take_all(), vec![Greeting("HELLO".into())]);
    Ok(())
}
