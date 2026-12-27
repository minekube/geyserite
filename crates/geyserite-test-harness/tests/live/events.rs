//! What a Bedrock player sees when something happens to an entity.
//!
//! `events.txt` has a scene per paragraph: the entities, what happens to them after `> `, and then
//! what the original Geyser sends. `GEYSERITE_LIVE_RECORD` writes these lines anew. Where chance decides,
//! as with mobs that do what they want or items that fall down, there only are some lines with `~ `,
//! which have to come at some time.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write;
use std::time::Duration;

use anyhow::{bail, ensure, Context, Result};
use bedrock_protocol_rs::packet::*;
use bedrock_protocol_rs::types::{entity_data_id as id, EntityDataMap, EntityFlag};
use geyserite_test_harness::client::{Client, ClientState, EntityClick, Moment};
use tokio::time::{sleep, Instant};

use crate::live::{Live, GROUND};
use crate::looks::{metadata_name, show, show_item, who};

const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/live/events.txt");
const X: i32 = 7000;
/// Mobs take their time
const OWN_WILL: Duration = Duration::from_secs(40);
const SETTLED: Duration = Duration::from_millis(300);

#[derive(Default)]
struct Scene {
    line: usize,
    summoned: Vec<String>,
    actions: Vec<String>,
    /// Has to come at some time
    awaited: Vec<String>,
    expected: BTreeSet<String>,
}

pub async fn every_event(live: &Live) -> Result<()> {
    let file = std::fs::read_to_string(FILE)?;
    let mut scenes: Vec<Scene> = file
        .split("\n\n")
        .scan(1, |line, text| {
            let scene = read(*line, text);
            *line += text.lines().count() + 1;
            Some(scene)
        })
        .collect();
    let records = std::env::var_os("GEYSERITE_LIVE_RECORD").is_some();
    let only = std::env::var("GEYSERITE_LIVE_SCENE").ok();
    let steve = live.join_at("Steve", X, 0).await?;
    let log_start = live.proxy.log_length();
    for command in ["time set midnight", "gamerule minecraft:mob_drops false", "gamerule minecraft:mob_griefing false"]
    {
        live.command(command).await?;
    }
    clean(live).await?;
    let mut wrong = String::new();
    for scene in scenes.iter_mut().filter(|it| only.as_ref().is_none_or(|only| it.summoned.join(" ").contains(only))) {
        if let Err(error) = play(live, &steve, scene, records).await {
            writeln!(wrong, "line {}: {}\n{error:#}", scene.line, scene.summoned.join(", "))?;
        }
    }
    for command in ["time set noon", "gamerule minecraft:mob_drops true", "gamerule minecraft:mob_griefing true"] {
        live.command(command).await?;
    }
    if records {
        std::fs::write(FILE, scenes.iter().map(Scene::write).collect::<Vec<_>>().join("\n"))?;
    }
    for line in live.proxy.log_since(log_start).iter().filter(|line| line.contains(" WARN] ")) {
        writeln!(wrong, "the proxy warns: {line}")?;
    }
    ensure!(wrong.is_empty(), "not everything happens as with the original\n{wrong}");
    steve.leave().await;
    Ok(())
}

fn read(line: usize, text: &str) -> Scene {
    let mut scene = Scene { line, ..Scene::default() };
    for line in text.lines() {
        if let Some(action) = line.strip_prefix("> ") {
            scene.actions.push(action.to_owned());
        } else if let Some(awaited) = line.strip_prefix("~ ") {
            scene.awaited.push(awaited.to_owned());
        } else if let Some(expected) = line.strip_prefix("  ") {
            scene.expected.insert(expected.to_owned());
        } else {
            scene.summoned.push(line.to_owned());
        }
    }
    scene
}

impl Scene {
    fn write(&self) -> String {
        let mut text = String::new();
        self.summoned.iter().for_each(|it| text.push_str(&format!("{it}\n")));
        self.actions.iter().for_each(|it| text.push_str(&format!("> {it}\n")));
        self.awaited.iter().for_each(|it| text.push_str(&format!("~ {it}\n")));
        self.expected.iter().for_each(|it| text.push_str(&format!("  {it}\n")));
        text
    }

    /// What does not fit to what the player saw
    fn differences(&self, seen: &BTreeSet<String>) -> String {
        let missing = |it: &&String| {
            if self.awaited.contains(it) {
                !seen.iter().any(|seen| seen.contains(&***it))
            } else {
                !seen.contains(&***it)
            }
        };
        let mut text = String::new();
        self.awaited.iter().chain(&self.expected).filter(missing).for_each(|it| text.push_str(&format!("  - {it}\n")));
        if self.awaited.is_empty() {
            seen.difference(&self.expected).for_each(|it| text.push_str(&format!("  + {it}\n")));
        } else if !text.is_empty() {
            seen.iter().for_each(|it| text.push_str(&format!("    {it}\n")));
        }
        text
    }
}

async fn play(live: &Live, steve: &Client, scene: &mut Scene, records: bool) -> Result<()> {
    for command in [
        "gamemode survival Steve",
        "effect clear Steve",
        "clear Steve",
        "experience set Steve 0 points",
        "experience set Steve 0 levels",
        "attribute Steve minecraft:max_health base set 1000",
    ] {
        live.paper.run(command).await?;
    }
    live.paper.run("effect give Steve minecraft:instant_health 1 20 true").await?;
    live.teleport(steve, X, GROUND, 0).await?;
    // Mobs can be quick
    let mut before = Story::new(&steve.state());
    let mut since = steve.now();
    for (index, summoned) in scene.summoned.iter().filter(|it| !it.starts_with('#')).enumerate() {
        let (entity, data) = summoned.split_once(" {").context("there is no data")?;
        let comma = if data == "}" { "" } else { "," };
        let z = 2 + 2 * index;
        let command = format!(
            "summon minecraft:{entity} {X}.5 {GROUND} {z}.5 {{Tags:[\"live\",\"e{index}\"],Silent:1b{comma}{data}"
        );
        live.command(&command).await?;
    }
    let count = scene.summoned.iter().filter(|it| !it.starts_with('#')).count();
    steve.until("they see everybody", |state| state.entities.len() >= count).await?;
    sleep(SETTLED).await;

    if scene.awaited.is_empty() {
        before = Story::new(&steve.state());
        since = steve.now();
    }
    let result = async {
        for action in &scene.actions {
            act(live, steve, action).await?;
        }
        let patience = match (records, scene.awaited.is_empty()) {
            (_, false) => OWN_WILL,
            (true, true) => Duration::from_secs(2),
            (false, true) => Duration::from_secs(5),
        };
        let deadline = Instant::now() + patience;
        let mut settled = Instant::now();
        let mut last = BTreeSet::new();
        loop {
            let seen = before.clone().tell(&steve.state(), since);
            if seen != last {
                settled = Instant::now();
                last.clone_from(&seen);
            }
            let differences = scene.differences(&seen);
            let done = differences.is_empty() && (!scene.awaited.is_empty() || settled.elapsed() > SETTLED);
            if done && !(records && scene.awaited.is_empty()) {
                return Ok(());
            }
            if Instant::now() > deadline {
                if records && scene.awaited.is_empty() {
                    scene.expected = seen;
                    return Ok(());
                }
                bail!("{differences}");
            }
            sleep(Duration::from_millis(50)).await;
        }
    }
    .await;
    let deadline = Instant::now() + Duration::from_secs(10);
    while !steve.state().entities.is_empty() {
        live.paper.run("kill @e[type=!player]").await?;
        ensure!(Instant::now() < deadline, "the entities do not disappear");
        sleep(Duration::from_millis(100)).await;
    }
    clean(live).await?;
    result
}

/// Takes away the blocks of a scene, and fills the holes that explosions made. Horses would eat grass.
async fn clean(live: &Live) -> Result<()> {
    for (from, to, block) in [(GROUND, GROUND + 4, "air"), (GROUND - 3, GROUND - 1, "stone")] {
        live.paper.run(&format!("fill {} {from} -8 {} {to} 24 minecraft:{block}", X - 8, X + 8)).await?;
    }
    Ok(())
}

/// Does something. What does not start with `you` is a command, in which `@0` is the first entity.
async fn act(live: &Live, steve: &Client, action: &str) -> Result<()> {
    let first = |state: &ClientState| {
        state.entities.iter().min_by(|a, b| a.1.position.z.total_cmp(&b.1.position.z)).map(|it| *it.0)
    };
    match action.split_once(' ') {
        Some(("you", "hit it")) => {
            let id = first(&steve.state()).context("there is nobody to hit")?;
            steve.click_entity(id, EntityClick::Attack).await
        }
        Some(("you", click)) if click.starts_with("click it") => {
            let times = click.split(' ').nth(2).map_or(Ok(1), str::parse)?;
            for _ in 0..times {
                let id = first(&steve.state()).context("there is nobody to click on")?;
                steve.click_entity(id, EntityClick::Interact).await?;
                sleep(Duration::from_millis(100)).await;
            }
            Ok(())
        }
        Some(("wait", seconds)) => {
            sleep(Duration::try_from_secs_f32(seconds.parse()?)?).await;
            Ok(())
        }
        Some(("have", item)) => {
            live.command(&format!("item replace entity Steve hotbar.0 with minecraft:{item}")).await?;
            steve.until(&format!("they have {item}"), |state| state.slot(0, 0).0 != "minecraft:air").await?;
            steve.hold(0).await
        }
        _ => {
            let mut command = action.to_owned();
            for index in 0..4 {
                command = command.replace(&format!("@{index}"), &format!("@e[tag=e{index},limit=1]"));
            }
            live.command(&command).await.map(|_| ())
        }
    }
}

/// Follows what every entity looks like, to tell what a packet changes
#[derive(Clone)]
struct Story {
    known: HashMap<u64, (String, EntityDataMap)>,
}

impl Story {
    fn new(state: &ClientState) -> Self {
        let entities = state.entities.iter().map(|(id, it)| (*id, (it.identifier.clone(), it.metadata.clone())));
        Self { known: entities.chain([(state.runtime_id, ("you".to_owned(), state.metadata.clone()))]).collect() }
    }

    fn tell(&mut self, state: &ClientState, since: Moment) -> BTreeSet<String> {
        let mut told = BTreeSet::new();
        for (_, packet) in since.packets(state) {
            told.extend(self.tell_packet(state, packet.as_ref()).into_iter().map(|it| it.replace("minecraft:", "")));
        }
        told
    }

    fn name(&self, runtime_id: u64) -> &str {
        self.known.get(&runtime_id).map_or("somebody", |(name, _)| name)
    }

    fn tell_packet(&mut self, state: &ClientState, packet: &dyn BedrockPacket) -> Vec<String> {
        let any = packet.as_any();
        macro_rules! on {
            ($($type:ty => |$packet:ident| $told:expr;)*) => {
                $(if let Some($packet) = any.downcast_ref::<$type>() {
                    return $told;
                })*
            };
        }
        on! {
            AddEntityPacket => |p| {
                self.known.insert(p.runtime_entity_id, (p.identifier.clone(), p.metadata.clone()));
                vec![format!("{} appears", p.identifier)]
            };
            AddItemEntityPacket => |p| {
                self.known.insert(p.runtime_entity_id, ("item".to_owned(), p.metadata.clone()));
                vec![format!("item appears as {}", show_item(state, &p.item_in_hand))]
            };
            RemoveEntityPacket => |_p| vec!["somebody disappears".to_owned()];
            SetEntityDataPacket => |p| self.tell_metadata(state, p);
            EntityEventPacket => |p| {
                vec![format!("{} event {:?} {}", self.name(p.runtime_entity_id), p.event_type, p.data)]
            };
            AnimatePacket => |p| vec![format!("{} animates {:?} {}", self.name(p.runtime_entity_id), p.action, p.data)];
            LevelEventPacket => |p| vec![format!("level event {} {}", p.event_type, p.data)];
            SpawnParticleEffectPacket => |p| vec![format!("particle {}", p.identifier)];
            LevelSoundEventPacket => |p| vec![format!("sound event {} {}", p.sound, p.identifier)];
            PlaySoundPacket => |p| vec![format!("sound {}", p.sound)];
            MobEffectPacket => |p| {
                let what = (p.event, p.effect_id, p.amplifier);
                vec![format!("{} effect {what:?} particles {}", self.name(p.runtime_entity_id), p.particles)]
            };
            TakeItemEntityPacket => |p| {
                vec![format!("{} takes {}", self.name(p.runtime_entity_id), self.name(p.item_runtime_entity_id))]
            };
            SetEntityLinkPacket => |p| {
                let link = &p.entity_link;
                vec![format!("{} {:?} {}", who(state, link.to), link.link_type, who(state, link.from))]
            };
            MobEquipmentPacket => |p| {
                let name = self.name(p.runtime_entity_id);
                vec![format!("{name} holds {} in {}", show_item(state, &p.item), p.container_id)]
            };
            MobArmorEquipmentPacket => |p| {
                let worn = [&p.helmet, &p.chestplate, &p.leggings, &p.boots, &p.body].map(|it| show_item(state, it));
                vec![format!("{} wears {}", self.name(p.runtime_entity_id), worn.join(" "))]
            };
            UpdateAttributesPacket => |p| {
                let name = self.name(p.runtime_entity_id);
                // Those of the player change at any time, as they get hungry when they heal
                let is_always_there = |name: &str| matches!(name, "minecraft:health" | "minecraft:player.hunger" | "minecraft:player.saturation" | "minecraft:player.exhaustion");
                let attributes = p.attributes.iter().filter(|it| p.runtime_entity_id != state.runtime_id || !is_always_there(&it.name));
                attributes.map(|it| format!("{name} {}={}/{}", it.name, it.value, it.maximum)).collect()
            };
        }
        Vec::new()
    }

    fn tell_metadata(&mut self, state: &ClientState, packet: &SetEntityDataPacket) -> Vec<String> {
        let Some((name, known)) = self.known.get_mut(&packet.runtime_entity_id) else {
            return vec!["the metadata of somebody unknown".to_owned()];
        };
        let mut told = Vec::new();
        for (&id, value) in &packet.metadata.entries {
            if known.entries.insert(id, value.clone()).as_ref() != Some(value) {
                // These count, and how far they come is a matter of time
                let value = match id {
                    id::AIR_SUPPLY
                    | id::FUSE_TIME
                    | id::HURT_TICKS
                    | id::STRUCTURAL_INTEGRITY
                    | id::DATA_LIFETIME_TICKS => "some".to_owned(),
                    _ => show(state, value),
                };
                told.push(format!("{name} {}={value}", metadata_name(id)));
            }
        }
        let was = known.flags;
        // Only the groups of flags that are in the packet
        known.flags.extend(packet.metadata.flags);
        for flag in (0..EntityFlag::COUNT).filter_map(EntityFlag::from_bit_index) {
            let is = known.flags.has(flag);
            if is != was.has(flag) {
                told.push(format!("{name} {}{flag:?}", if is { "+" } else { "-" }));
            }
        }
        told.extend(
            packet
                .properties
                .int_properties
                .iter()
                .map(|it| format!("{name} property {}", state.show_property(name, it.index, it.value))),
        );
        told
    }
}
