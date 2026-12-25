//! Bedrock clients play on a real Paper server through the proxy. `e2e/README.md` says how to run it.
//!
//! In every scenario each packet of the proxy has to survive our codec without a changed byte, the
//! log has to stay free of errors, and nobody may stay on the server afterwards.

mod digging;
mod entities;
mod join;
mod live;
mod load;
mod movement;
mod players;
mod talk;
mod vehicles;
mod world;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use anyhow::{bail, ensure, Context, Result};
use futures::future::LocalBoxFuture;
use geyserite_test_harness::{Geyserite, Paper};

use live::Live;

type Scenario = for<'a> fn(&'a Live) -> LocalBoxFuture<'a, Result<()>>;

macro_rules! scenarios {
    ($($module:ident::$name:ident),* $(,)?) => {
        [$((concat!(stringify!($module), "::", stringify!($name)), (|live| Box::pin($module::$name(live))) as Scenario)),*]
    };
}

const USAGE: &str = "Usage: cargo test -p geyserite-test-harness --test live -- [name...] [--list]
Runs the scenarios with one of the names in theirs, or all but the long ones of load.";
const LONGEST: Duration = Duration::from_secs(90);

#[tokio::main]
async fn main() -> Result<ExitCode> {
    let scenarios = scenarios![
        join::raknet,
        join::nethernet,
        join::every_version,
        join::with_resource_packs,
        join::ten_in_a_row,
        join::lost_client,
        players::keep_what_is_theirs,
        players::see_each_other,
        players::come_and_go,
        world::chunks,
        world::blocks_change,
        world::break_and_place,
        world::chest,
        world::death,
        world::dimensions,
        world::long_teleports,
        entities::mob,
        entities::dropped_item,
        entities::item_frame,
        entities::armor_stand,
        entities::horse,
        entities::villager,
        movement::impulses,
        movement::quick_teleports,
        movement::no_answers,
        movement::bed,
        movement::along_blocks,
        movement::gliders,
        movement::special_blocks,
        movement::ladder,
        movement::water,
        movement::powder_snow,
        movement::sneak_below_slabs,
        movement::emotes,
        digging::times,
        digging::cracks_of_others,
        vehicles::horse,
        vehicles::boat,
        vehicles::boat_breaks,
        vehicles::pig,
        vehicles::minecart,
        vehicles::on_a_vehicle,
        vehicles::teleports,
        talk::chat,
        talk::commands,
        talk::dialogs,
        talk::transfer,
        load::twenty_at_once,
    ];
    let (options, names): (Vec<String>, Vec<String>) = std::env::args().skip(1).partition(|it| it.starts_with('-'));
    if let Some(option) = options.iter().find(|it| *it != "--list") {
        bail!("unknown option {option}\n{USAGE}");
    }
    let is_long = |name: &str| name.starts_with("load::");
    let is_chosen = |name: &str| {
        if names.is_empty() { !is_long(name) } else { names.iter().any(|it| name.contains(&**it)) }
    };
    let chosen: Vec<_> = scenarios.iter().filter(|(name, _)| is_chosen(name)).collect();
    ensure!(!chosen.is_empty(), "no scenario is called {}\n{USAGE}", names.join(" or "));
    if !options.is_empty() {
        chosen.iter().for_each(|(name, _)| println!("{name}"));
        return Ok(ExitCode::SUCCESS);
    }

    // What the clients themselves have to say, such as with bedrock_protocol_rs=debug
    if let Ok(filter) = std::env::var("GEYSERITE_LIVE_CLIENT_LOG") {
        tracing_subscriber::fmt().with_env_filter(filter).init();
    }
    let binary = proxy_binary()?;
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let keeps_paper = std::env::var_os("GEYSERITE_LIVE_KEEP_PAPER").is_some();
    let started = Instant::now();
    let result = async {
        let paper = Paper::start(keeps_paper).await?;
        let proxy = Geyserite::start(&binary, &directory.join("proxy"), paper.port).await?;
        println!("Paper and the proxy run after {:.1} s", started.elapsed().as_secs_f32());
        let mut live = Live::new(paper, proxy).await?;
        let mut failed = Vec::new();
        for (name, scenario) in chosen {
            let begun = Instant::now();
            let longest = if is_long(name) { LONGEST + load::duration()? } else { LONGEST };
            let problems = live.check(*scenario, longest).await;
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
        live.proxy.save_log(&log)?;
        println!("The log of the proxy is in {}", log.display());
        live.stop().await.context("the proxy does not stop")?;
        Ok::<_, anyhow::Error>(failed)
    };
    let result = tokio::select! {
        result = result => result,
        _ = tokio::signal::ctrl_c() => Err(anyhow::anyhow!("interrupted")),
    };
    if !keeps_paper {
        Paper::remove().await?;
    }
    let failed = result?;
    println!("{} failed, {:.0} s", failed.len(), started.elapsed().as_secs_f32());
    Ok(if failed.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

/// The proxy of this checkout, built like the tests, or the one of `GEYSERITE_BIN`
fn proxy_binary() -> Result<PathBuf> {
    if let Some(binary) = std::env::var_os("GEYSERITE_BIN") {
        return Ok(binary.into());
    }
    let mut build = std::process::Command::new(env!("CARGO"));
    build.args(["build", "-p", "geyserite-standalone"]);
    if !cfg!(debug_assertions) {
        build.arg("--release");
    }
    // About this test. Some dependencies are built again when they change.
    for (name, _) in std::env::vars_os() {
        if name.to_str().is_some_and(|it| it.starts_with("CARGO_MANIFEST_") || it.starts_with("CARGO_PKG_")) {
            build.env_remove(name);
        }
    }
    build.current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    ensure!(build.status()?.success(), "the proxy can not be built");
    // The tests are in <target>/<profile>/deps
    let tests = std::env::current_exe()?;
    let profile = tests.ancestors().nth(2).context("the tests are not in a target directory")?;
    Ok(profile.join("geyserite"))
}
