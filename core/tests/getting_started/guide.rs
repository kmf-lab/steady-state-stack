use steady_state::*;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Greeting(pub String);

async fn internal_behavior<C: SteadyActor>(
    mut actor: C,
    rx: SteadyRx<Greeting>,
    tx: SteadyTx<Greeting>,
) -> Result<(), Box<dyn Error>> {
    let mut rx = rx.acquire_guard().await;
    let mut tx = tx.acquire_guard().await;

    while actor.is_running(&mut || rx.is_closed_and_empty() && tx.mark_closed()) {
        let _clean = await_for_all!(actor.wait_avail(&mut rx, 1), actor.wait_vacant(&mut tx, 1));

        if let Some(msg) = actor.try_take(&mut rx) {
            // Process: uppercase the greeting
            let reply = Greeting(msg.0.to_uppercase());
            let _ = actor.try_send(&mut tx, reply);
        }
    }
    Ok(())
}

pub async fn run(
    context: SteadyActorShadow,
    rx: SteadyRx<Greeting>,
    tx: SteadyTx<Greeting>,
) -> Result<(), Box<dyn Error>> {
    let actor = context.into_spotlight([&rx], [&tx]);

    if actor.use_internal_behavior {
        internal_behavior(actor, rx, tx).await
    } else {
        actor.simulated_behavior(sim_runners!(rx, tx)).await
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    init_logging(LogLevel::Info, None)?;

    let mut graph = GraphBuilder::for_production()
        .with_telemetry_metric_features(true) // enable the telemetry server
        .build(());

    let (input_tx, input_rx) = graph
        .channel_builder()
        .with_capacity(64)
        .build_channel::<Greeting>();
    let (output_tx, output_rx) = graph
        .channel_builder()
        .with_capacity(64)
        .build_channel::<Greeting>();

    graph.actor_builder().with_name("greeter").build(
        move |context| run(context, input_rx.clone(), output_tx.clone()),
        ScheduleAs::SoloAct,
    );

    graph.start();

    // Send a test message and close the input channel
    input_tx.testing_send_all(vec![Greeting("hello".into())], true);

    // Keep the graph running so you can open the telemetry dashboard
    std::thread::sleep(Duration::from_secs(30));

    graph.request_shutdown();
    graph.block_until_stopped(Duration::from_secs(5))?;

    println!("{:?}", output_rx.testing_take_all());
    Ok(())
}
