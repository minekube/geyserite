//! Bedrock clients play on a network of servers: our proxy in front of Velocity or Gate in front of
//! two Paper servers. `e2e/README.md` says how to run it.
//!
//! As in `live`, each packet has to survive our codec without a changed byte, the log has to stay
//! free of errors, and nobody may stay on a server afterwards.

#![expect(clippy::large_futures, clippy::print_stdout, clippy::unwrap_used, reason = "it is a test")]

mod containers;
mod failures;
mod messages;
mod players;
mod stage;
mod switch;

use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use anyhow::{bail, ensure, Context, Result};
use futures::future::LocalBoxFuture;
use geyserite_test_harness::process::proxy_binary;

use containers::{Front, Network};
use stage::Stage;

type Scenario = for<'a> fn(&'a Stage) -> LocalBoxFuture<'a, Result<()>>;

macro_rules! scenarios {
    ($($module:ident::$name:ident),* $(,)?) => {
        [$((concat!(stringify!($module), "::", stringify!($name)), (|stage| Box::pin($module::$name(stage))) as Scenario)),*]
    };
}

const USAGE: &str = "Usage: cargo test -p geyserite-test-harness --test network -- [name...] [--list]
Runs the scenarios with one of the names in theirs, or all.
GEYSERITE_NETWORK_FRONT=gate puts Gate in front of the servers instead of Velocity.";
const LONGEST: Duration = Duration::from_secs(180);

#[tokio::main]
async fn main() -> Result<ExitCode> {
    let scenarios = scenarios![
        switch::there_and_back,
        switch::over_nethernet,
        switch::leaves_nothing_behind,
        switch::with_everything_open,
        switch::while_riding,
        switch::while_dead,
        switch::between_dimensions,
        switch::while_chunks_load,
        switch::quickly,
        switch::thirty_times,
        players::are_known_by_floodgate,
        players::have_names_that_java_allows,
        players::see_each_other_again,
        players::switch_at_the_same_time,
        players::need_the_right_key,
        messages::of_floodgate,
        messages::of_the_proxy,
        failures::nobody_there,
        failures::kicked_to_the_other_server,
        failures::kicked_from_the_last_server,
        failures::server_goes_down,
        failures::proxy_goes_down,
        failures::transfer,
    ];
    let (options, names): (Vec<String>, Vec<String>) = std::env::args().skip(1).partition(|it| it.starts_with('-'));
    if let Some(option) = options.iter().find(|it| *it != "--list") {
        bail!("unknown option {option}\n{USAGE}");
    }
    let is_chosen = |name: &str| names.is_empty() || names.iter().any(|it| name.contains(&**it));
    let chosen: Vec<_> = scenarios.iter().filter(|(name, _)| is_chosen(name)).collect();
    ensure!(!chosen.is_empty(), "no scenario is called {}\n{USAGE}", names.join(" or "));
    if !options.is_empty() {
        chosen.iter().for_each(|(name, _)| println!("{name}"));
        return Ok(ExitCode::SUCCESS);
    }
    if let Ok(filter) = std::env::var("GEYSERITE_LIVE_CLIENT_LOG") {
        tracing_subscriber::fmt().with_env_filter(filter).init();
    }
    let front = match std::env::var("GEYSERITE_NETWORK_FRONT").as_deref() {
        Err(_) | Ok("velocity") => Front::Velocity,
        Ok("gate") => Front::Gate,
        Ok(other) => bail!("there is no proxy called {other}\n{USAGE}"),
    };
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join("network");
    let binary = proxy_binary()?;
    let keeps = std::env::var_os("GEYSERITE_LIVE_KEEP_PAPER").is_some();
    let started = Instant::now();
    let result = async {
        let network = Network::start(&directory, front, keeps).await?;
        let mut stage = Stage::new(network, front, &binary, &directory.join("proxy")).await?;
        println!("The network with {front:?} runs after {:.1} s", started.elapsed().as_secs_f32());
        let mut failed = Vec::new();
        for (name, scenario) in chosen {
            let begun = Instant::now();
            let problems = stage.check(name, *scenario, LONGEST).await;
            let seconds = begun.elapsed().as_secs_f32();
            if problems.is_empty() {
                println!("ok      {name} ({seconds:.1} s)");
            } else {
                println!("FAILED  {name} ({seconds:.1} s)");
                problems.iter().for_each(|problem| println!("          {}", problem.replace('\n', "\n          ")));
                failed.push(*name);
            }
        }
        let log = directory.join("proxy.log");
        stage.save_log(&log)?;
        println!("The log of the proxy is in {}", log.display());
        if !failed.is_empty() {
            // What nobody told the player is only in there
            let log = directory.join(format!("{}.log", front.service()));
            std::fs::write(&log, stage.network.log(front.service(), started.elapsed().as_secs() + 1).await?)?;
            println!("The log of {front:?} is in {}", log.display());
        }
        stage.stop().await.context("the proxy does not stop")?;
        Ok::<_, anyhow::Error>(failed)
    };
    let result = tokio::select! {
        result = result => result,
        _ = tokio::signal::ctrl_c() => Err(anyhow::anyhow!("interrupted")),
    };
    if !keeps {
        Network::remove(&directory).await?;
    }
    let failed = result?;
    println!("{} failed, {:.0} s", failed.len(), started.elapsed().as_secs_f32());
    Ok(if failed.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}
