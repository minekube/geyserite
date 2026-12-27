//! The same players do the same things through Geyserite and through the Java Geyser, and everything
//! they get is compared. `e2e/README.md` says how to run it.
//!
//! The packets stay in memory. Only the fields that differ are printed.

#![expect(clippy::large_futures, clippy::print_stdout, reason = "it is a test")]

mod blocks;
mod changes;
mod effects;
mod entities;
mod items;
mod known;
mod people;
mod screens;
mod stage;
mod travel;
mod vehicles;
mod world;

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use anyhow::{ensure, Context, Result};
use futures::future::LocalBoxFuture;
use geyserite_test_harness::client::{Version, VERSIONS};
use geyserite_test_harness::compare::{compare_steps, Finding, Recording};
use geyserite_test_harness::{proxy_binary, Geyserite, JavaGeyser, Paper, PaperServer};

use stage::{Stage, GROUND};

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

const USAGE: &str = "Usage: cargo test -p geyserite-test-harness --test compare -- [name...] [--list] [--all] [--show=<packet>] [--bedrock=<version>]
Runs the scenarios with one of the names in theirs, or all of them. --all does not shorten the report,
--show prints every packet of a type from both proxies, such as --show=PlayerList, and --bedrock lets
the players use an older version, such as --bedrock=26.40.";
/// What a problem begins with if the players could not go on
const FAILED: &str = "stopped";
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
        world::actions,
        world::dimensions after freeze,
        entities::every_entity after summon_all,
        entities::variants after summon_variants,
        changes::frames,
        changes::texts,
        changes::mobs,
        changes::things,
        changes::projectiles,
        changes::together,
        changes::own_player,
        items::every_item,
        items::with_components,
        items::containers,
        items::of_entities,
        effects::every_sound,
        effects::every_particle,
        people::screens,
        people::conditions,
        people::others,
        blocks::lids,
        blocks::by_redstone,
        blocks::music,
        blocks::bells,
        blocks::beacon,
        blocks::signs,
        blocks::beds,
        blocks::fills,
        blocks::brewing,
        blocks::touched,
        screens::dialogs,
        screens::menus,
        screens::on_top,
        screens::sky,
        vehicles::every_vehicle,
        vehicles::changes,
        vehicles::driving,
        vehicles::passengers,
        vehicles::striders,
        travel::portals after build_portals,
        travel::teleports after build_portals,
        travel::riders after build_portals,
        travel::together after build_portals,
        travel::joins_elsewhere after build_portals,
    ];
    let (options, names): (Vec<String>, Vec<String>) = std::env::args().skip(1).partition(|it| it.starts_with('-'));
    let is_option =
        |it: &String| matches!(&**it, "--list" | "--all") || it.starts_with("--show=") || it.starts_with("--bedrock=");
    ensure!(options.iter().all(is_option), "{USAGE}");
    let chosen: Vec<_> =
        scenarios.iter().filter(|it| names.is_empty() || names.iter().any(|name| it.name.contains(&**name))).collect();
    ensure!(!chosen.is_empty(), "no scenario is called {}\n{USAGE}", names.join(" or "));
    if options.iter().any(|it| it == "--list") {
        chosen.iter().for_each(|it| println!("{}", it.name));
        return Ok(ExitCode::SUCCESS);
    }
    let shown: Vec<&str> = options.iter().filter_map(|it| it.strip_prefix("--show=")).collect();
    let version = match options.iter().find_map(|it| it.strip_prefix("--bedrock=")) {
        Some(name) => {
            VERSIONS.into_iter().find(|it| it.name == name).with_context(|| format!("no version {name}\n{USAGE}"))?
        }
        None => newest_version()?,
    };
    let shortens = !options.iter().any(|it| it == "--all");
    if let Ok(filter) = std::env::var("GEYSERITE_LIVE_CLIENT_LOG") {
        tracing_subscriber::fmt().with_env_filter(filter).init();
    }

    let directory = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let binary = proxy_binary()?;
    let keeps_servers = std::env::var_os("GEYSERITE_LIVE_KEEP_PAPER").is_some();
    let result = async {
        for proxy in ["java-geyser", "proxy"] {
            std::fs::create_dir_all(directory.join(proxy))?;
            // Only operators may see the game rules, and nobody is one without a plugin
            let permissions = "default-permissions:\n  - geyser.command.gamerules\n";
            std::fs::write(directory.join(proxy).join("permissions.yml"), permissions)?;
        }
        let paper = Paper::start(PaperServer::COMPARE, keeps_servers).await?;
        let java = JavaGeyser::start(&directory.join("java-geyser"), paper.port).await?;
        let rust = Geyserite::start(&binary, &directory.join("proxy"), paper.port).await?;
        // Paper has game rules, a time and a weather for each world
        for dimension in ["minecraft:overworld", "minecraft:the_nether", "minecraft:the_end", "compare:blocks"] {
            for command in [
                "gamerule minecraft:spawn_mobs false",
                "gamerule minecraft:advance_time false",
                "gamerule minecraft:advance_weather false",
                "gamerule minecraft:random_tick_speed 0",
                "gamerule minecraft:natural_health_regeneration false",
                "gamerule minecraft:mob_drops false",
                "gamerule minecraft:respawn_radius 0",
                "time set midnight",
                "weather clear",
            ] {
                let answer = paper.run(&format!("execute in {dimension} run {command}")).await?;
                ensure!(!answer.contains("<--[HERE]"), "{command} in {dimension}: {answer}");
            }
        }
        // The Java Geyser sends other things to the first player: the ids of its recipes start at one, and it
        // tells that it loads the language. And everybody has died before, so all players know where.
        for proxy in [java.address, rust.address] {
            let stage = Stage::new(&paper, version, [proxy, proxy], java.address);
            let steve = stage.join_over(proxy, "Steve").await?;
            stage.command(&format!("execute in minecraft:overworld run tp Steve 0.5 {GROUND} 0.5 0 0")).await?;
            // A run before this one may have left another
            stage.command(&format!("spawnpoint Steve 0 {GROUND} 0")).await?;
            stage.command("kill Steve").await?;
            steve.respawn().await?;
            stage.leave(steve).await?;
        }
        let mut known = known::Known::default();
        let mut count = 0;
        for scenario in chosen {
            let begun = Instant::now();
            // Some scenarios stop the time, so that both proxies see the same
            paper.run("tick unfreeze").await?;
            if let Some(set) = scenario.set {
                set(&Stage::new(&paper, version, [rust.address, java.address], java.address))
                    .await
                    .with_context(|| scenario.name)?;
            }
            let (of_java, mut java_problems) =
                play(scenario, Stage::new(&paper, version, [java.address, rust.address], java.address), &shown).await;
            let log_start = rust.log_length();
            let (of_rust, mut rust_problems) =
                play(scenario, Stage::new(&paper, version, [rust.address, java.address], java.address), &shown).await;
            let log = rust.log_since(log_start);
            // What our codec makes of a packet is no difference if both proxies send the packet
            let of_both: Vec<_> = java_problems.iter().filter(|it| rust_problems.contains(it)).cloned().collect();
            for problems in [&mut java_problems, &mut rust_problems] {
                problems.retain(|problem| !of_both.contains(problem));
            }
            let java_problems = java_problems.into_iter().map(|problem| format!("java: {problem}"));
            let rust_problems = rust_problems.into_iter().map(|problem| format!("rust: {problem}"));
            let mut problems: Vec<_> = java_problems.chain(rust_problems).collect();
            problems.extend(
                of_both.into_iter().filter(|it| it.starts_with(FAILED)).map(|problem| format!("both: {problem}")),
            );
            let ignored = paper.ignored_data(begun.elapsed().as_secs() + 1).await?;
            problems.extend(ignored.into_iter().map(|problem| format!("Paper: {problem}")));
            problems.extend(log.iter().filter(|line| line.contains(" ERROR] ")).map(|line| format!("proxy: {line}")));
            for (proxy, recording) in [("java", &of_java), ("rust", &of_rust)] {
                for step in &recording.steps {
                    for (_, tree) in &step.shown {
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

/// The newest one that the Java Geyser knows too
fn newest_version() -> Result<Version> {
    let newest = JavaGeyser::newest_bedrock()?;
    VERSIONS.into_iter().find(|version| version.protocol == newest).context("the version is unknown")
}

/// Lets the players do everything through one of the proxies. What they got until a mistake is compared as well.
async fn play(scenario: &Scenario, stage: Stage<'_>, shown: &[&str]) -> (Recording, Vec<String>) {
    stage.show(shown);
    let mut problems = Vec::new();
    match tokio::time::timeout(LONGEST, (scenario.play)(&stage)).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => problems.push(format!("{FAILED}: {error:#}")),
        Err(_) => problems.push(format!("{FAILED}: not done after {LONGEST:?}")),
    }
    if !problems.is_empty() {
        if let Err(error) = stage.reset_all().await {
            problems.push(format!("{FAILED}: the players keep what they have: {error:#}"));
        }
    }
    let (recording, joined) = stage.finish();
    for watch in joined {
        watch.close().await;
        // What our codec does not write as it was. Metadata and NBT come out of hash maps, whose order the
        // game does not care about.
        let problems_of = watch.problems().into_iter().filter(|problem| !is_order(problem));
        problems.extend(problems_of.map(|problem| format!("{}: {problem}", watch.name())));
    }
    (recording, problems)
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
