//! The same players do the same things through Geyserite and through the Java Geyser, and everything
//! they get is compared. `e2e/README.md` says how to run it.
//!
//! The packets stay in memory. Only the fields that differ are printed.

mod effects;
mod entities;
mod items;
mod known;
mod people;
mod stage;
mod world;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use anyhow::{ensure, Context, Result};
use futures::future::LocalBoxFuture;
use geyserite_test_harness::compare::{compare_steps, Finding, Recording};
use geyserite_test_harness::{Geyserite, JavaGeyser, Paper, PaperServer};

use stage::Stage;

type Play = for<'a> fn(&'a Stage) -> LocalBoxFuture<'a, Result<()>>;

/// `set` builds what both proxies look at, once. `play` is what the players do, once for each proxy.
struct Scenario {
    name: &'static str,
    set: Option<Play>,
    play: Play,
}

macro_rules! scenarios {
    ($($module:ident::$name:ident $(after $set:ident)?),* $(,)?) => {
        [$(Scenario {
            name: concat!(stringify!($module), "::", stringify!($name)),
            set: None$(.or(Some((|stage| Box::pin($module::$set(stage))) as Play)))?,
            play: |stage| Box::pin($module::$name(stage)),
        }),*]
    };
}

const USAGE: &str = "Usage: cargo test -p geyserite-test-harness --test compare -- [name...] [--list] [--all] [--show=<packet>]
Runs the scenarios with one of the names in theirs, or all of them. --all does not shorten the report,
and --show prints every packet of a type from both proxies, such as --show=PlayerList.";
const LONGEST: Duration = Duration::from_secs(600);
/// The differences of a kind that are printed
const EXAMPLES: usize = 3;
const LONGEST_VALUE: usize = 400;

#[tokio::main]
async fn main() -> Result<ExitCode> {
    let scenarios = scenarios![
        world::join,
        world::every_block after freeze,
        world::block_entities after build_block_entities,
        entities::every_entity after summon_all,
        items::every_item,
        items::with_components,
        items::containers,
        items::of_entities,
        effects::every_sound,
        effects::every_particle,
        people::screens,
        people::conditions,
        people::others,
    ];
    let (options, names): (Vec<String>, Vec<String>) = std::env::args().skip(1).partition(|it| it.starts_with('-'));
    ensure!(options.iter().all(|it| matches!(&**it, "--list" | "--all") || it.starts_with("--show=")), "{USAGE}");
    let chosen: Vec<_> =
        scenarios.iter().filter(|it| names.is_empty() || names.iter().any(|name| it.name.contains(&**name))).collect();
    ensure!(!chosen.is_empty(), "no scenario is called {}\n{USAGE}", names.join(" or "));
    if options.iter().any(|it| it == "--list") {
        chosen.iter().for_each(|it| println!("{}", it.name));
        return Ok(ExitCode::SUCCESS);
    }
    let shown: Vec<&str> = options.iter().filter_map(|it| it.strip_prefix("--show=")).collect();
    let shortens = !options.iter().any(|it| it == "--all");
    if let Ok(filter) = std::env::var("GEYSERITE_LIVE_CLIENT_LOG") {
        tracing_subscriber::fmt().with_env_filter(filter).init();
    }

    let directory = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let binary = proxy_binary()?;
    let keeps_servers = std::env::var_os("GEYSERITE_LIVE_KEEP_PAPER").is_some();
    let result = async {
        let paper = Paper::start(PaperServer::COMPARE, keeps_servers).await?;
        let java = JavaGeyser::start(&directory.join("java-geyser"), paper.port).await?;
        let rust = Geyserite::start(&binary, &directory.join("proxy"), paper.port).await?;
        for command in [
            "gamerule minecraft:spawn_mobs false",
            "gamerule minecraft:advance_time false",
            "gamerule minecraft:advance_weather false",
            "gamerule minecraft:random_tick_speed 0",
            "gamerule minecraft:natural_health_regeneration false",
            "time set midnight",
            "weather clear",
        ] {
            paper.run(command).await?;
        }
        // The Java Geyser sends other things to the first player: the ids of its recipes start at one, and it
        // tells that it loads the language
        for proxy in [java.address, rust.address] {
            let stage = Stage::new(&paper, proxy, proxy);
            stage.leave(stage.join_over(proxy, "Steve").await?).await?;
        }
        let mut known = known::Known::default();
        let mut count = 0;
        for scenario in chosen {
            let begun = Instant::now();
            // Some scenarios stop the time, so that both proxies see the same
            paper.run("tick unfreeze").await?;
            if let Some(set) = scenario.set {
                set(&Stage::new(&paper, rust.address, java.address)).await.with_context(|| scenario.name)?;
            }
            let mut problems = Vec::new();
            let of_java = play(scenario, Stage::new(&paper, java.address, rust.address), "Java", &mut problems).await;
            let log_start = rust.log_length();
            let of_rust = play(scenario, Stage::new(&paper, rust.address, java.address), "Rust", &mut problems).await;
            let log = rust.log_since(log_start);
            problems.extend(log.iter().filter(|line| line.contains(" ERROR] ")).map(|line| format!("proxy: {line}")));
            for packet in &shown {
                for (proxy, recording) in [("java", &of_java), ("rust", &of_rust)] {
                    for (step, tree) in recording.packets_of(packet) {
                        println!("{proxy} {}, {}: {tree}", step.player, step.name);
                    }
                }
            }
            let findings = compare_steps(&of_java, &of_rust);
            let findings: Vec<_> = findings.into_iter().filter(|it| !known.is_known(it)).collect();
            println!(
                "== {}: {} differences, {} problems, {:.0} s",
                scenario.name,
                findings.len(),
                problems.len(),
                begun.elapsed().as_secs_f32()
            );
            count += findings.len() + problems.len();
            problems.iter().for_each(|problem| println!("  {problem}"));
            report(&findings, if shortens { EXAMPLES } else { usize::MAX });
        }
        rust.save_log(&directory.join("proxy.log"))?;
        known.report();
        anyhow::Ok(count)
    };
    let count = result.await?;
    if !keeps_servers {
        JavaGeyser::remove().await?;
        Paper::remove(PaperServer::COMPARE).await?;
    }
    println!("{count} differences");
    Ok(if count == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

/// Lets the players do everything through one of the proxies. What they got until a mistake is compared as well.
async fn play(scenario: &Scenario, stage: Stage<'_>, proxy: &str, problems: &mut Vec<String>) -> Recording {
    match tokio::time::timeout(LONGEST, (scenario.play)(&stage)).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => problems.push(format!("{proxy}: {error:#}")),
        Err(_) => problems.push(format!("{proxy}: not done after {LONGEST:?}")),
    }
    if !problems.is_empty() {
        // Whoever is still there keeps nothing for the next scenario. Nobody has to be there.
        if let Err(error) = stage.reset("@a").await {
            problems.push(format!("{proxy}: the players keep what they have: {error:#}"));
        }
    }
    let (recording, joined) = stage.finish();
    for watch in joined {
        watch.close().await;
        // What our codec does not write as it was. Metadata and NBT come out of hash maps, whose order the
        // game does not care about.
        let problems_of = watch.problems().into_iter().filter(|problem| !is_order(problem));
        problems.extend(problems_of.map(|problem| format!("{proxy}: {}: {problem}", watch.name())));
    }
    recording
}

fn is_order(problem: &str) -> bool {
    let words: Vec<&str> = problem.split(' ').collect();
    matches!(words[..], [_, "of", before, "bytes", "gets", after, "bytes", ..] if before == after)
}

/// Prints the differences of a kind together, such as the same field of many entities.
fn report(findings: &[Finding], examples: usize) {
    let mut kinds: BTreeMap<(&str, &str, &str, String), Vec<&Finding>> = BTreeMap::new();
    for finding in findings {
        let path = without_places(&finding.difference.path);
        kinds.entry((&finding.step, &finding.player, finding.packet, path)).or_default().push(finding);
    }
    let mut last = ("", "");
    for ((step, player, packet, _), findings) in kinds {
        if last != (step, player) {
            println!("  {step}, {player}:");
            last = (step, player);
        }
        for Finding { difference, .. } in findings.iter().take(examples) {
            println!("    {packet}{}", difference.path);
            for (proxy, value) in [("java", &difference.java), ("rust", &difference.rust)] {
                println!("      {proxy} {}", value.as_deref().map_or("-".to_owned(), short));
            }
        }
        if findings.len() > examples {
            println!("    ... and {} more", findings.len() - examples);
        }
    }
}

fn short(value: &str) -> String {
    match value.char_indices().nth(LONGEST_VALUE) {
        Some((end, _)) => format!("{}... ({} bytes)", &value[..end], value.len()),
        None => value.to_owned(),
    }
}

/// The path of a field without the elements of lists
fn without_places(path: &str) -> String {
    let mut depth = 0;
    path.chars()
        .filter(|character| {
            depth += i32::from(*character == '[');
            let is_inside = depth > 0;
            depth -= i32::from(*character == ']');
            !is_inside
        })
        .collect()
}

/// The proxy of this checkout, or the one of `GEYSERITE_BIN`
fn proxy_binary() -> Result<PathBuf> {
    if let Some(binary) = std::env::var_os("GEYSERITE_BIN") {
        return Ok(binary.into());
    }
    let mut build = std::process::Command::new(env!("CARGO"));
    build.args(["build", "-p", "geyserite-standalone"]);
    if !cfg!(debug_assertions) {
        build.arg("--release");
    }
    build.current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    ensure!(build.status()?.success(), "the proxy can not be built");
    // The tests are in <target>/<profile>/deps
    let tests = std::env::current_exe()?;
    let profile = tests.ancestors().nth(2).context("the tests are not in a target directory")?;
    Ok(profile.join("geyserite"))
}
