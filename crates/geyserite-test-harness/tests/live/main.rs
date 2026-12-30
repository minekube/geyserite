//! Bedrock clients play on a real Paper server through the proxy. `e2e/README.md` says how to run it.
//!
//! In every scenario each packet of the proxy has to survive our codec without a changed byte, the
//! log has to stay free of errors, and nobody may stay on the server or in the proxy afterwards. The proxy
//! ends itself if its threads wait for each other for ever.

#![expect(clippy::large_futures, clippy::print_stdout, clippy::unwrap_used, reason = "it is a test")]

mod adventures;
mod blocks;
mod builder;
mod catalog;
mod configuration;
mod containers;
mod digging;
mod entities;
mod events;
mod fighting;
mod forms;
mod items;
mod join;
mod live;
mod load;
mod looks;
mod mappings;
mod movement;
mod nbt;
mod players;
mod talk;
mod tall;
mod texts;
mod vehicles;
mod versions;
mod workstations;
mod world;

use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use anyhow::{bail, ensure, Context, Result};
use futures::future::LocalBoxFuture;
use geyserite_test_harness::{proxy_binary_with_deadlock_detection, Geyserite, Paper, PaperServer};

use live::Live;

type Scenario = for<'a> fn(&'a Live) -> LocalBoxFuture<'a, Result<()>>;

macro_rules! scenarios {
    ($($module:ident::$name:ident),* $(,)?) => {
        [$((concat!(stringify!($module), "::", stringify!($name)), (|live| Box::pin($module::$name(live))) as Scenario)),*]
    };
}

const USAGE: &str = "Usage: cargo test -p geyserite-test-harness --test live -- [name...] [--list] [--tall]
Runs the scenarios with one of the names in theirs, or all but the long ones of load and those of tall.
With --tall the overworld has 2,032 blocks from bottom to top, and those of tall are the only ones by default.";
const LONGEST: Duration = Duration::from_secs(90);

#[tokio::main]
async fn main() -> Result<ExitCode> {
    let scenarios = scenarios![
        join::raknet,
        join::nethernet,
        join::with_resource_packs,
        join::ten_in_a_row,
        join::lost_client,
        configuration::resource_packs,
        configuration::code_of_conduct,
        configuration::dialog,
        versions::play_with_each,
        versions::too_old_or_too_new,
        players::keep_what_is_theirs,
        players::see_each_other,
        players::come_and_go,
        world::chunks,
        world::blocks_change,
        world::break_and_place,
        world::chest,
        world::slot_of_the_server,
        world::death,
        world::dimensions,
        world::long_teleports,
        world::view_distance,
        blocks::every_block,
        blocks::every_block_alone,
        blocks::block_entities,
        catalog::every_item,
        catalog::components,
        catalog::creative_menu,
        catalog::creative_actions,
        catalog::pick_block,
        texts::book,
        texts::long_pages,
        texts::sign,
        texts::lectern,
        builder::command_block,
        builder::structure_block,
        entities::mob,
        entities::dropped_item,
        entities::item_frame,
        entities::first_painting,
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
        movement::turned_by_the_server,
        movement::pistons,
        movement::riptide,
        fighting::shield,
        fighting::throwing,
        digging::times,
        digging::cracks_of_others,
        vehicles::horse,
        vehicles::boat,
        vehicles::boat_breaks,
        vehicles::pig,
        vehicles::minecart,
        vehicles::on_a_vehicle,
        vehicles::teleports,
        vehicles::happy_ghast,
        vehicles::nautilus,
        vehicles::camel,
        workstations::anvil,
        workstations::anvil_with_a_book,
        workstations::smithing,
        workstations::brewing,
        workstations::beacon,
        workstations::stonecutter,
        workstations::cartography,
        workstations::loom,
        workstations::enchanting,
        workstations::grindstone,
        workstations::trade,
        items::move_and_split,
        items::equipment,
        items::reload_recipes,
        items::crossbow,
        items::aim,
        items::lodestone_compass,
        adventures::end_portal,
        adventures::fishing,
        adventures::dragon,
        adventures::spectator,
        adventures::interaction,
        looks::every_entity,
        events::every_event,
        items::chest_above_the_nether,
        items::eat_and_drink,
        items::craft_without_a_table,
        items::read_a_book,
        containers::double_chest,
        containers::six_rows_without_a_block,
        containers::storage_blocks,
        containers::crafter,
        containers::donkey,
        containers::llama,
        containers::furnaces,
        talk::chat,
        talk::commands,
        talk::dialogs,
        talk::transfer,
        forms::statistics,
        forms::advancements,
        forms::settings,
        forms::gamerules,
        forms::floodgate,
        load::twenty_at_once,
        tall::build,
        tall::build_far_away,
        tall::climb_and_fall,
        tall::vehicle,
        tall::teleports,
        tall::death,
        tall::dimensions,
        tall::come_back,
    ];
    let (options, names): (Vec<String>, Vec<String>) = std::env::args().skip(1).partition(|it| it.starts_with('-'));
    let has = |option: &str| options.iter().any(|it| it == option);
    if let Some(option) = options.iter().find(|it| !["--list", "--tall"].contains(&it.as_str())) {
        bail!("unknown option {option}\n{USAGE}");
    }
    let is_long = |name: &str| name.starts_with("load::");
    let is_chosen = |name: &str| {
        if names.is_empty() {
            !is_long(name) && name.starts_with("tall::") == has("--tall")
        } else {
            names.iter().any(|it| name.contains(&**it))
        }
    };
    let chosen: Vec<_> = scenarios.iter().filter(|(name, _)| is_chosen(name)).collect();
    ensure!(!chosen.is_empty(), "no scenario is called {}\n{USAGE}", names.join(" or "));
    if has("--list") {
        chosen.iter().for_each(|(name, _)| println!("{name}"));
        return Ok(ExitCode::SUCCESS);
    }

    // What the clients themselves have to say, such as with bedrock_protocol_rs=debug
    if let Ok(filter) = std::env::var("GEYSERITE_LIVE_CLIENT_LOG") {
        tracing_subscriber::fmt().with_env_filter(filter).init();
    }
    let binary = proxy_binary_with_deadlock_detection()?;
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let keeps_paper = std::env::var_os("GEYSERITE_LIVE_KEEP_PAPER").is_some();
    let started = Instant::now();
    let (server, extras) = if has("--tall") {
        (PaperServer::TALL, &[("GEYSER_EXTRAS_SHOW_TALL_WORLDS", "true")][..])
    } else {
        (PaperServer::LIVE, &[][..])
    };
    let result = async {
        let paper = Paper::start(server, keeps_paper).await?;
        let proxy = Geyserite::start_with(&binary, &directory.join("proxy"), paper.port, extras).await?;
        println!("Paper and the proxy run after {:.1} s", started.elapsed().as_secs_f32());
        let mut live = Live::new(paper, proxy).await?;
        let mut failed = Vec::new();
        for (name, scenario) in chosen {
            let begun = Instant::now();
            let longest = match name.split("::").next() {
                Some("load") => LONGEST + load::duration()?,
                // They look at a thousand entities
                Some("looks" | "events") => LONGEST * 10,
                // The dragon takes its time to fly and to die
                Some("adventures") => LONGEST * 3,
                _ => LONGEST,
            };
            let problems = live.check(*scenario, longest).await;
            let seconds = begun.elapsed().as_secs_f32();
            if problems.is_empty() {
                println!("ok      {name} ({seconds:.1} s)");
            } else {
                println!("FAILED  {name} ({seconds:.1} s)");
                problems.iter().for_each(|problem| println!("          {}", problem.replace('\n', "\n          ")));
                failed.push(*name);
            }
            if !live.proxy.is_running()? {
                println!("The proxy ended, so nobody can play the others");
                break;
            }
        }
        let log = directory.join("proxy.log");
        live.proxy.save_log(&log)?;
        println!("The log of the proxy is in {}", log.display());
        if live.proxy.is_running()? {
            live.stop().await.context("the proxy does not stop")?;
        }
        Ok::<_, anyhow::Error>(failed)
    };
    let result = tokio::select! {
        result = result => result,
        _ = tokio::signal::ctrl_c() => Err(anyhow::anyhow!("interrupted")),
    };
    if !keeps_paper {
        Paper::remove(server).await?;
    }
    let failed = result?;
    println!("{} failed, {:.0} s", failed.len(), started.elapsed().as_secs_f32());
    Ok(if failed.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}
