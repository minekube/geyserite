//! What every entity looks like for a Bedrock player.
//!
//! `looks.txt` has the summoned entities, and below each one what the original Geyser sends for it.
//! `GEYSERITE_LIVE_RECORD` writes that file anew, see `e2e/README.md`.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::time::Duration;

use anyhow::{ensure, Context, Result};
use bedrock_protocol_rs::types::{entity_data_id as id, EntityDataValue, EntityFlag, ItemData};
use geyserite_protocol_java::data::EntityType;
use geyserite_test_harness::client::{Client, ClientState, SeenEntity, PATIENCE};
use tokio::time::{sleep, Instant};

use crate::live::{Live, GROUND};

const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/live/looks.txt");
/// The entities float around this place in a square, so that nothing touches them
const MIDDLE: i32 = 6000;
const HEIGHT: i32 = GROUND + 10;
/// Paper only sends paintings that are less than 32 blocks away, also those in the corners
const ROW: i32 = 9;
const SPACE: i32 = 5;
/// Whoever is there and does not change for this long is complete
const SETTLED: Duration = Duration::from_millis(250);
/// Almost all entities have these
const USUAL: [EntityFlag; 4] =
    [EntityFlag::CanClimb, EntityFlag::Breathing, EntityFlag::HasCollision, EntityFlag::HasGravity];

struct Case {
    line: usize,
    /// The type of the entity and its data, as in the command that summons it
    summoned: String,
    expected: Vec<String>,
}

impl Case {
    fn entity(&self) -> &str {
        self.summoned.split(' ').next().unwrap_or_default()
    }
}

pub async fn every_entity(live: &Live) -> Result<()> {
    let file = std::fs::read_to_string(FILE)?;
    let mut cases = read(&file)?;
    every_type_is_there(&cases)?;
    let records = std::env::var_os("GEYSERITE_LIVE_RECORD").is_some();
    let steve = live.join_at("Steve", MIDDLE, 0).await?;
    let log_start = live.proxy.log_length();
    // Nothing burns in the night, and nothing is left of who dies
    for command in ["time set midnight", "gamerule minecraft:mob_drops false", "gamerule minecraft:entity_drops false"]
    {
        live.command(command).await?;
    }
    let mut wrong = String::new();
    let mut result = Ok(());
    for cases in cases.chunks_mut((ROW * ROW) as usize) {
        result = look_at(live, &steve, cases, records, &mut wrong).await;
        if result.is_err() {
            break;
        }
    }
    for command in ["time set noon", "gamerule minecraft:mob_drops true", "gamerule minecraft:entity_drops true"] {
        live.command(command).await?;
    }
    result?;
    if records {
        std::fs::write(FILE, write(&file, &cases))?;
        steve.leave().await;
        return Ok(());
    }
    for line in live.proxy.log_since(log_start).iter().filter(|line| line.contains(" WARN] ")) {
        writeln!(wrong, "the proxy warns: {line}")?;
    }
    ensure!(wrong.is_empty(), "not everything looks as with the original\n{wrong}");
    steve.leave().await;
    Ok(())
}

/// Summons some entities next to each other, looks at them and removes them.
async fn look_at(live: &Live, steve: &Client, cases: &mut [Case], records: bool, wrong: &mut String) -> Result<()> {
    for (index, case) in cases.iter().enumerate() {
        let (x, z) = place(index);
        for command in support(case.entity(), x, z) {
            live.command(&command).await?;
        }
        let (entity, data) = case.summoned.split_once(' ').context("there is no data")?;
        let data = data.strip_prefix('{').context("the data has no {")?;
        let comma = if data == "}" { "" } else { "," };
        let (x, z) = (x as f32 + 0.5, z as f32 + 0.5);
        let command = format!("summon minecraft:{entity} {x} {HEIGHT} {z} {{NoAI:1b,NoGravity:1b{comma}{data}");
        let answer = live.command(&command).await?;
        ensure!(answer.contains("Summoned"), "line {}: {answer}", case.line);
    }
    let (mut seen, mut since) = (looks(&steve.state(), cases.len()), Instant::now());
    let deadline = Instant::now() + if records { Duration::from_secs(3) } else { PATIENCE };
    while Instant::now() < deadline {
        sleep(Duration::from_millis(50)).await;
        let now = looks(&steve.state(), cases.len());
        if now != seen {
            (seen, since) = (now, Instant::now());
        } else if !records
            && since.elapsed() > SETTLED
            && cases.iter().zip(&seen).all(|(case, seen)| case.expected == *seen)
        {
            break;
        }
    }
    for (case, seen) in cases.iter_mut().zip(seen) {
        if records {
            case.expected = seen;
        } else if case.expected != seen {
            writeln!(wrong, "line {}: {}", case.line, case.summoned)?;
            case.expected.iter().filter(|it| !seen.contains(it)).for_each(|it| wrong.push_str(&format!("  - {it}\n")));
            seen.iter().filter(|it| !case.expected.contains(it)).for_each(|it| wrong.push_str(&format!("  + {it}\n")));
        }
    }
    remove(live, steve, cases.len()).await
}

async fn remove(live: &Live, steve: &Client, count: usize) -> Result<()> {
    let deadline = Instant::now() + PATIENCE;
    loop {
        // Slimes fall apart
        live.paper.run("kill @e[type=!player]").await?;
        let (from, to) = (MIDDLE - ROW * SPACE / 2 - 2, MIDDLE + ROW * SPACE / 2 + 2);
        let (north, south) = (from - MIDDLE, to - MIDDLE);
        live.paper
            .run(&format!("fill {from} {} {north} {to} {} {south} minecraft:air", HEIGHT - 1, HEIGHT + 4))
            .await?;
        let left: Vec<_> = {
            let state = steve.state();
            let blocks = looks(&state, count).into_iter().flatten();
            state.entities.values().map(|it| it.identifier.clone()).chain(blocks).collect()
        };
        if left.is_empty() {
            return Ok(());
        }
        ensure!(Instant::now() < deadline, "after everything was removed there still is {}", left.join(", "));
        sleep(Duration::from_millis(100)).await;
    }
}

fn place(index: usize) -> (i32, i32) {
    let index = index as i32;
    let from_middle = |number| number * SPACE - (ROW - 1) * SPACE / 2;
    (MIDDLE + from_middle(index % ROW), from_middle(index / ROW))
}

/// What some entities need to stay where they are
fn support(entity: &str, x: i32, z: i32) -> Vec<String> {
    let (below, behind) = (HEIGHT - 1, z - 1);
    match entity {
        "painting" => {
            vec![format!("fill {} {below} {behind} {} {} {behind} minecraft:stone", x - 2, x + 2, HEIGHT + 4)]
        }
        "item_frame" | "glow_item_frame" | "cushion" => vec![
            format!("setblock {x} {HEIGHT} {behind} minecraft:stone"),
            format!("setblock {x} {below} {z} minecraft:stone"),
        ],
        "leash_knot" => vec![format!("setblock {x} {HEIGHT} {z} minecraft:oak_fence")],
        _ => Vec::new(),
    }
}

fn read(file: &str) -> Result<Vec<Case>> {
    let mut cases: Vec<Case> = Vec::new();
    for (index, line) in file.lines().enumerate().filter(|(_, line)| !line.is_empty() && !line.starts_with('#')) {
        match line.strip_prefix("  ") {
            Some(expected) => {
                cases.last_mut().context("the file starts with no entity")?.expected.push(expected.to_owned());
            }
            None => cases.push(Case { line: index + 1, summoned: line.to_owned(), expected: Vec::new() }),
        }
    }
    Ok(cases)
}

/// The same file with what the cases expect now
fn write(file: &str, cases: &[Case]) -> String {
    let mut cases = cases.iter();
    let mut written = String::new();
    for line in file.lines().filter(|line| !line.starts_with("  ")) {
        written.push_str(line);
        written.push('\n');
        if !line.is_empty() && !line.starts_with('#') {
            for expected in cases.next().into_iter().flat_map(|case| &case.expected) {
                written.push_str(&format!("  {expected}\n"));
            }
        }
    }
    written
}

fn every_type_is_there(cases: &[Case]) -> Result<()> {
    let missing: Vec<_> = (0..)
        .map_while(EntityType::from_id)
        // Nobody can summon them
        .filter(|entity| !matches!(entity, EntityType::Player | EntityType::FishingBobber))
        .map(|entity| snake_case(&format!("{entity:?}")))
        // It is gone too soon, `events` has it
        .filter(|name| name != "lightning_bolt" && !cases.iter().any(|case| case.entity() == name))
        .collect();
    ensure!(missing.is_empty(), "looks.txt does not have {}", missing.join(", "));
    Ok(())
}

fn snake_case(name: &str) -> String {
    let mut snake = String::new();
    for letter in name.chars() {
        if letter.is_uppercase() && !snake.is_empty() {
            snake.push('_');
        }
        snake.push(letter.to_ascii_lowercase());
    }
    snake
}

/// What the player sees at every place
fn looks(state: &ClientState, count: usize) -> Vec<Vec<String>> {
    let mut looks = vec![Vec::new(); count];
    for entity in state.entities.values() {
        let at = &entity.position;
        // Paintings are a bit away from their place, but never half the space
        let closest = |value: f32, middle: i32| {
            let first = middle as f32 + 0.5 - ((ROW - 1) * SPACE / 2) as f32;
            ((value - first) / SPACE as f32).round() as usize
        };
        let index = closest(at.z, 0) * ROW as usize + closest(at.x, MIDDLE);
        let (x, z) = place(index);
        let (x, z) = (x as f32 + 0.5, z as f32 + 0.5);
        match looks.get_mut(index) {
            // The parts of a dragon are far away until it moves
            Some(look) if (at.x - x).abs() < SPACE as f32 => look.push(describe(state, entity, (x, z))),
            _ => {}
        }
    }
    for (index, look) in looks.iter_mut().enumerate() {
        let (x, z) = place(index);
        let block = state.block(x, HEIGHT, z).filter(|it| !matches!(*it, "minecraft:air" | "minecraft:oak_fence"));
        if let Some(block) = block {
            let data = state.block_entities.get(&(x, HEIGHT, z)).map(|nbt| show_nbt(nbt.as_map()));
            look.push(format!("the block {block} {}", data.unwrap_or_default()));
        }
        look.sort();
    }
    looks
}

fn describe(state: &ClientState, entity: &SeenEntity, (x, z): (f32, f32)) -> String {
    let mut text = entity.identifier.clone();
    let mut say = |what: String| {
        text.push(' ');
        text.push_str(&what);
    };
    let off = [entity.position.x - x, entity.position.y - HEIGHT as f32, entity.position.z - z];
    if off.iter().any(|it| it.abs() > 0.005) {
        // Fireworks still fly
        let height = if off[1] > ROW as f32 { "up".to_owned() } else { short(off[1]) };
        say(format!("at {} {height} {}", short(off[0]), short(off[2])));
    }
    let vehicle = state.vehicles.get(&entity.unique_id);
    match entity.yaw.round() {
        0.0 => {}
        // In a boat, their number on the server decides to which side animals look
        90.0 | 270.0 if vehicle.is_some() => say("yaw sideways".to_owned()),
        yaw => say(format!("yaw {yaw}")),
    }
    if let Some(vehicle) = vehicle {
        say(format!("on {}", who(state, *vehicle)));
    }
    let metadata = &entity.metadata;
    for (&id, value) in &metadata.entries {
        let value = match (id, value) {
            // Those count down
            (id::AIR_SUPPLY, EntityDataValue::Short(1..300)) | (id::FUSE_TIME, _) => "some".to_owned(),
            _ => show(state, value),
        };
        say(format!("{}={value}", metadata_name(id)));
    }
    for flag in (0..EntityFlag::COUNT).filter_map(EntityFlag::from_bit_index) {
        if metadata.has_flag(flag) != USUAL.contains(&flag) {
            say(format!("{}{flag:?}", if metadata.has_flag(flag) { '+' } else { '-' }));
        }
    }
    for (name, value) in &entity.properties {
        say(format!("{name}={value}"));
    }
    for (name, (value, maximum)) in &entity.attributes {
        say(match name.as_str() {
            "minecraft:health" => format!("{name}={}/{}", short(*value), short(*maximum)),
            _ => format!("{name}={}", short(*value)),
        });
    }
    let worn = ["head", "chest", "legs", "feet", "body"].into_iter().zip(&entity.armor);
    for (where_, item) in [("hand", &entity.hand), ("offhand", &entity.offhand)].into_iter().chain(worn) {
        if !item.is_air() {
            say(format!("{where_}={}", show_item(state, item)));
        }
    }
    text.replace("minecraft:", "")
}

pub fn show(state: &ClientState, value: &EntityDataValue) -> String {
    match value {
        EntityDataValue::Byte(value) => value.to_string(),
        EntityDataValue::Short(value) => value.to_string(),
        EntityDataValue::Int(value) => value.to_string(),
        EntityDataValue::Float(value) => short(*value),
        EntityDataValue::String(value) => format!("{value:?}"),
        EntityDataValue::Nbt(value) => match geyserite_test_harness::client::read_nbt(value) {
            Ok(nbt) => show_nbt(nbt.as_map()),
            Err(error) => format!("broken NBT, {error:#}"),
        },
        EntityDataValue::Vector3i(x, y, z) => format!("{x},{y},{z}"),
        // All of them are entities
        EntityDataValue::Long(value) => who(state, *value),
        EntityDataValue::Vector3f(x, y, z) => format!("{},{},{}", short(*x), short(*y), short(*z)),
    }
}

/// Every connection has its own ids
pub fn who(state: &ClientState, unique_id: i64) -> String {
    if unique_id == state.unique_id {
        return "you".to_owned();
    }
    match state.entities.values().find(|it| it.unique_id == unique_id) {
        Some(entity) => entity.identifier.clone(),
        None if unique_id <= 0 => unique_id.to_string(),
        None => "somebody".to_owned(),
    }
}

pub fn show_item(state: &ClientState, item: &ItemData) -> String {
    format!("{}:{}*{}", state.item_name(item), item.damage, item.count)
}

fn show_nbt(nbt: &std::collections::HashMap<String, nbtx::Value>) -> String {
    let is_told = |(key, value): &(&String, &nbtx::Value)| match key.as_str() {
        "x" | "y" | "z" => false,
        "tag" | "display" => !has_only_a_name(value),
        _ => true,
    };
    let sorted: BTreeMap<_, _> = nbt.iter().filter(is_told).collect();
    let entries: Vec<_> = sorted
        .into_iter()
        .map(|(key, value)| match key.as_str() {
            // It depends on the order of a hash map
            "GeyserHash" => format!("{key}:some"),
            _ => format!("{key}:{}", show_value(value)),
        })
        .collect();
    format!("{{{}}}", entries.join(","))
}

/// Since 26.70 the original gives every item its Java name, which is a mistake
fn has_only_a_name(value: &nbtx::Value) -> bool {
    let nbtx::Value::Compound(nbt) = value else { return false };
    nbt.iter().all(|(key, value)| key == "Name" || key == "display" && has_only_a_name(value))
}

fn show_value(value: &nbtx::Value) -> String {
    match value {
        nbtx::Value::Compound(nbt) => show_nbt(nbt),
        nbtx::Value::List(values) => format!("[{}]", values.iter().map(show_value).collect::<Vec<_>>().join(",")),
        nbtx::Value::Float(value) => short(*value),
        nbtx::Value::Byte(value) => value.to_string(),
        nbtx::Value::Short(value) => value.to_string(),
        nbtx::Value::Int(value) => value.to_string(),
        nbtx::Value::String(value) => format!("{value:?}"),
        other => format!("{other:?}"),
    }
}

/// With three decimals at most
fn short(value: f32) -> String {
    let rounded = (value * 1000.0).round() / 1000.0;
    // There is a -0
    (rounded + 0.0).to_string()
}

pub fn metadata_name(id: u32) -> String {
    let name = match id {
        id::STRUCTURAL_INTEGRITY => "integrity",
        id::VARIANT => "variant",
        id::COLOR => "color",
        id::NAME => "name",
        id::OWNER_EID => "owner",
        id::TARGET_EID => "target",
        id::AIR_SUPPLY => "air",
        id::EFFECT_COLOR => "effect_color",
        id::EFFECT_AMBIENCE => "effect_ambience",
        id::CARRY_BLOCK_STATE => "carried_block",
        id::LEASH_HOLDER => "leash_holder",
        id::SCALE => "scale",
        id::AIR_SUPPLY_MAX => "max_air",
        id::MARK_VARIANT => "mark_variant",
        id::WIDTH => "width",
        id::HEIGHT => "height",
        id::FUSE_TIME => "fuse",
        id::SEAT_OFFSET => "seat",
        id::SEAT_LOCK_RIDER_ROTATION => "seat_locks_rotation",
        id::SEAT_LOCK_RIDER_ROTATION_DEGREES => "seat_max_rotation",
        id::SEAT_HAS_ROTATION => "seat_rotates",
        id::SEAT_ROTATION_OFFSET_DEGREES => "seat_rotation",
        id::SHULKER_PEEK_AMOUNT => "peek",
        id::SHULKER_ATTACH_FACE => "attach_face",
        id::STRENGTH => "strength",
        id::STRENGTH_MAX => "max_strength",
        id::NAMETAG_ALWAYS_SHOW => "always_show_name",
        id::PUFFED_STATE => "puffed",
        id::FREEZING_EFFECT_STRENGTH => "freezing",
        id::TRADE_TIER => "trade_tier",
        id::HITBOX => "hitbox",
        id::VISIBLE_MOB_EFFECTS => "effects",
        _ => return format!("#{id}"),
    };
    name.to_owned()
}
