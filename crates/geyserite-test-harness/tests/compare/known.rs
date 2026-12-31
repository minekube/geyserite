//! Differences that are meant to be there

use std::collections::BTreeMap;

use geyserite_test_harness::compare::Finding;

/// The packet, a part of the path of the field, the end of this path, and why it may differ
const KNOWN: [(&str, &str, &str, &str); 37] = [
    ("ServerToClientHandshake", "", ".jwt", "has a new key for each player"),
    ("StartGame", "", ".world_template_id", "is random"),
    ("StartGame", "", ".vanilla_block_data.block_id", HASH_MAP),
    ("StartGame", ".nbt.properties order", "", HASH_MAP),
    ("ItemComponent", "geyser_custom:", ".runtime_id", HASH_MAP),
    ("SyncEntityProperty", "sulfur_cube_archetype\"].enum order", "", HASH_MAP),
    ("Entity", "[waypoint ", ".client_position_authority", SAME_WAYPOINT),
    ("Entity", "[waypoint ", ".entity_unique_id", SAME_WAYPOINT),
    ("LevelEvent", "", " 2001]", "the Java Geyser lost the effect of a broken block by mistake, see level_event.rs"),
    (
        "ModalFormRequest",
        ".form_data.buttons order",
        "",
        "advancements come as the server sends them, not out of a hash map",
    ),
    (
        "SpawnParticleEffect",
        "minecraft:note_particle",
        ".molang_variables_json",
        "the notes of a jukebox have random colors",
    ),
    (
        "SpawnParticleEffect",
        "sculk_sensor_redstone_particle",
        ".molang_variables_json",
        "each dust has a random brightness",
    ),
    ("LevelChunk", "\"JigsawBlock\"", ".target_pool", "the Java Geyser never finds the pool, see jigsaw.rs"),
    ("Blocks", ".data.display_item.", "", "a vault shows random items"),
    ("PlaySound", "ambient.weather.", ".pitch", "the pitch of thunder is random"),
    ("PlaySound", "chest", ".pitch", LID),
    ("PlaySound", "block.barrel.", ".pitch", LID),
    ("PlaySound", "random.shulkerbox", ".pitch", LID),
    ("PlaySound", "\"open", ".pitch", LID),
    ("PlaySound", "\"close", ".pitch", LID),
    ("PlaySound", "\"tile.piston.", ".pitch", LID),
    ("PlaySound", "\"portal.travel\"", ".pitch", "the server gives portals a random pitch"),
    ("LevelChunk", "block_entities[\"EndGateway\"]", ".Age", "the server counts it up all the time"),
    ("AddEntity", "\"minecraft:tnt\"", ".motion.0", TNT),
    ("AddEntity", "\"minecraft:tnt\"", ".motion.2", TNT),
    ("Entity", "[<minecraft:tnt ", ".x", TNT),
    ("Entity", "[<minecraft:tnt ", ".z", TNT),
    ("Entity", "[<minecraft:tnt ", ".motion.x", TNT),
    ("Entity", "[<minecraft:tnt ", ".motion.z", TNT),
    ("Entity", "[<minecraft:strider ", ".head_yaw", STRIDER),
    ("Entity", "[<minecraft:strider ", "].yaw", STRIDER),
    ("Entity", "[<minecraft:strider ", ".pitch", STRIDER),
    ("PlaySound", "\"fire.ignite\"", ".pitch", "the server gives flint and steel a random pitch"),
    ("PlaySound", "\"pick_berries.", ".pitch", "the server gives berries a random pitch"),
    ("PlaySound", "\"power.on.sculk_sensor\"", ".pitch", SENSOR),
    ("PlaySound", "\"power.off.sculk_sensor\"", ".pitch", SENSOR),
    ("PlaySound", "_down.big_dripleaf\"", ".pitch", "the server gives leaves a random pitch"),
];
/// Differences that only one kind of step may have: the packet, a part of the name of the step, a part of the path of
/// the field, the end of this path, and why it may differ
const KNOWN_IN_STEP: [(&str, &str, &str, &str, &str); 57] = [
    ("Entity", "item {Item:{id:\"minecraft:diamond_sword\"", "[<item ", ".AIR_SUPPLY", ITEM),
    ("Entity", "item {Item:{id:\"minecraft:diamond_sword\"", "[<item ", ".AIR_SUPPLY_MAX", ITEM),
    ("Entity", "item {Item:{id:\"minecraft:diamond_sword\"", "[<item ", ".COLOR", ITEM),
    ("Entity", "item {Item:{id:\"minecraft:diamond_sword\"", "[<item ", ".HEIGHT", ITEM),
    ("Entity", "item {Item:{id:\"minecraft:diamond_sword\"", "[<item ", ".SCALE", ITEM),
    ("Entity", "item {Item:{id:\"minecraft:diamond_sword\"", "[<item ", ".WIDTH", ITEM),
    ("Entity", "wither_skull {dangerous:", "[<minecraft:wither_skull", ".AIR_SUPPLY", SKULL),
    ("Entity", "wither_skull {dangerous:", "[<minecraft:wither_skull", ".AIR_SUPPLY_MAX", SKULL),
    ("Entity", "wither_skull {dangerous:", "[<minecraft:wither_skull", ".COLOR", SKULL),
    ("Entity", "wither_skull {dangerous:", "[<minecraft:wither_skull", ".HEIGHT", SKULL),
    ("Entity", "wither_skull {dangerous:", "[<minecraft:wither_skull", ".SCALE", SKULL),
    ("Entity", "wither_skull {dangerous:", "[<minecraft:wither_skull", ".WIDTH", SKULL),
    ("Entity", " is back", "", ".AIR_SUPPLY", PLAYER),
    ("Entity", " is back", "", ".FREEZING_EFFECT_STRENGTH", PLAYER),
    ("Entity", "comes home after ", "", ".AIR_SUPPLY", PLAYER),
    ("Entity", "comes home after ", "", ".FREEZING_EFFECT_STRENGTH", PLAYER),
    ("Entity", "follows ", "", ".AIR_SUPPLY", PLAYER),
    ("Entity", "follows ", "", ".FREEZING_EFFECT_STRENGTH", PLAYER),
    ("DebugDrawer", "text_display text:", "", "[2]", SAME_TEXT),
    ("DebugDrawer", "text_display {shadow:1b}", "", "[0]", SAME_TEXT),
    (
        "DebugDrawer",
        "left_rotation:[0f,0f,0f,0f]",
        "",
        "[0]",
        "the Java Geyser sends a rotation that is no number, see text_display.rs",
    ),
    ("AddPainting", "the zoo", "", "]", ALBAN),
    ("Entity", "the zoo", "", "[<painting at 2048.5 -59.5 24.0>]", ALBAN),
    ("SpawnParticleEffect", "shulker_bullet", "\"minecraft:large_explosion\"", "]", "it bursts at random places"),
    ("AddEntity", "a dispenser", "\"minecraft:armor_stand\"", ".head_rotation", "its head turns by chance"),
    (
        "Entity",
        "a dispenser",
        "[<minecraft:armor_stand ",
        ".pitch",
        "it is the yaw if the server only turned it, and 0 if it moved, too",
    ),
    ("Entity", "sweet_berry_bush[age=3]", "[<item minecraft:sweet_berries ", "]", BERRIES),
    ("EntityEvent", "sweet_berry_bush[age=3]", "[<item minecraft:sweet_berries ", "", BERRIES),
    ("RemoveEntity", "sweet_berry_bush[age=3]", "[<item minecraft:sweet_berries ", "", BERRIES),
    ("MobEffect", "nautilus", "[<the player>]", "", "the nautilus gives it again every two seconds"),
    ("SetEntityLink", "Steve on one of them", " order of ", "elements", ONE_PACKET),
    ("SetEntityLink", "a boat with a baby", "", "[2]", ONE_PACKET),
    ("EntityEvent", "no striders", " order of ", "elements", KILLED),
    ("EntityEvent", "loses all of them", " order of ", "elements", KILLED),
    (
        "Entity",
        "destroys the bed",
        "[<Alex>]",
        ".y",
        "the server only sometimes tells again where they are, so they still have the height of a bed",
    ),
    ("AddEntity", "dead", "\"minecraft:parrot\"", "", PARROT),
    ("Entity", "dead", "[<minecraft:parrot ", "", PARROT),
    ("Entity", "gets on the ", "[waypoint ", ".world_position.position.1", RIDER),
    ("Entity", "gets on the ", "[waypoint ", ".world_position.position.2", RIDER),
    ("Entity", "gets off the ", "[waypoint ", ".world_position.position.1", RIDER),
    ("Entity", "gets off the ", "[waypoint ", ".world_position.position.2", RIDER),
    (
        "MovePlayer",
        "gets off a ",
        "[<the player>",
        "]",
        "it depends on where they look, and that is something else for the server in the middle of each tick",
    ),
    ("MovePlayer", "loses a ", "[<the player>", "]", RIDER),
    ("MovePlayer", "from the end", "[<the player>", ".on_ground", PORTAL),
    ("MovePlayer", "into the end", "[<the player>", ".on_ground", PORTAL),
    ("MobArmorEquipment", " left", "[<", "", "the server only sometimes tells what they take off before they leave"),
    ("EntityEvent", "after a ", " order of ", "elements", KILLED),
    ("AddEntity", "egg and ", "\"minecraft:chicken\"", "", CHICKEN),
    ("Entity", "egg and ", "[<minecraft:chicken ", "]", CHICKEN),
    ("EntityEvent", "egg and ", "[<minecraft:chicken ", "", CHICKEN),
    ("PlaySound", "egg and ", "\"mob.baby_chicken.", "", CHICKEN),
    ("RemoveEntity", "egg and ", "[<minecraft:chicken ", "", CHICKEN),
    ("Blocks", "an anvil that falls", "[403 -60 5]", ".block", ANVIL),
    ("Blocks", "many blocks at once", "[403 -60 5]", ".block", ANVIL),
    (
        "Blocks",
        "water on lava",
        "[397 -60 -3]",
        ".block before",
        "the water can come before the server says that there is lava",
    ),
    ("Blocks", "a sticky piston", "", ".block", HEAD),
    ("Blocks", "a sticky piston", "", ".block before[0]", HEAD),
];
const ITEM: &str = "the Java Geyser forgets the metadata when an item becomes another one, see ItemEntity.setItem";
const SKULL: &str = "the Java Geyser forgets the metadata when a skull becomes another entity, see WitherSkullEntity";
const PLAYER: &str =
    "the Java Geyser doesn't send it again to those who see a player again, see PlayerEntity.resetMetadata";
const CHICKEN: &str = "whether there is a chicken in an egg is random";
const SAME_TEXT: &str = "the Java Geyser sends a text again if nothing is different for Bedrock";
const ALBAN: &str = "the Java Geyser waits for ever for the first painting, see painting.rs";
const PARROT: &str = "how a parrot flies away is random";
const RIDER: &str =
    "for the server riders are where their vehicle is in one half of each tick, and on it in the other one";
const PORTAL: &str = "they can still fall when the portal takes them";
const ONE_PACKET: &str = "both changes can come in one packet of the server";
const KILLED: &str = "the server kills them in any order";
const BERRIES: &str = "how many berries fall down is random";
const ANVIL: &str = "whether an anvil is damaged when it falls is random";
const HEAD: &str =
    "the proxies place a normal head when the piston stops, and the server a sticky one before or after that";

/// The steps and entities in `KNOWN_IN_STEP` of which the Java Geyser can say something else, as they depend on chance
const CHANCE: [(&str, &str); 7] = [
    ("sweet_berry_bush[age=3]", "[<item "),
    ("a dispenser", "[<minecraft:armor_stand "),
    ("destroys the bed", "[<Alex>]"),
    ("egg and ", "[<minecraft:chicken "),
    ("dead", "[<minecraft:parrot "),
    ("gets on the ", "[waypoint "),
    ("gets off the ", "[waypoint "),
];

/// What the server changes with each tick, and how much. One of the proxies can be a tick ahead.
const TICKING: [(&str, &str, f64); 13] = [
    ("[<minecraft:tnt ", ".FUSE_TIME.0", 1.0),
    // Fish on land
    ("[<minecraft:", ".AIR_SUPPLY.0", 1.0),
    // It shakes for ten ticks after a hit
    ("[<minecraft:boat ", ".HURT_TICKS.0", 1.0),
    ("[<minecraft:boat ", ".STRUCTURAL_INTEGRITY.0", 1.0),
    // How fast somebody falls who is on the ground
    ("[<the player>]", ".motion.y", 0.081),
    // How far it comes until it hits the fence, which stops it in one tick or the next
    ("[<minecraft:horse ", "].x", 0.17),
    ("[<minecraft:horse ", "].z", 0.17),
    ("[<minecraft:camel ", "].z", 0.06),
    // It thaws by 2 of 140
    ("[<minecraft:cow ", ".FREEZING_EFFECT_STRENGTH.0", 0.0143),
    ("[<minecraft:cow ", ".attribute \"minecraft:movement\".value", 0.00072),
    // How far it sinks into a cobweb, rounded
    ("[<minecraft:armor_stand ", "].y", 0.011),
    // It freezes by 1 of 140
    ("[<minecraft:armor_stand ", ".FREEZING_EFFECT_STRENGTH.0", 0.0072),
    ("[<minecraft:armor_stand ", ".attribute \"minecraft:movement\".value", 0.00036),
];

fn is_a_tick_apart(finding: &Finding) -> bool {
    let Finding { packet, difference, .. } = finding;
    let number = |side: &Option<String>| side.as_deref()?.parse::<f64>().ok();
    let (Some(java), Some(rust)) = (number(&difference.java), number(&difference.rust)) else {
        return false;
    };
    let is_it =
        |&&(part, end, _): &&(&str, &str, f64)| difference.path.contains(part) && difference.path.ends_with(end);
    // The command that stops the time comes one tick earlier or later
    let is_time = *packet == "SetTime" && difference.path.ends_with(".time") && (java - rust).abs() <= 1.0;
    is_time
        || *packet == "Entity" && TICKING.iter().find(is_it).is_some_and(|(_, _, tick)| (java - rust).abs() <= *tick)
}

/// Where Steve stands at home, in the yard and after a night there. The server sometimes tells again what the blocks
/// around them are, although they are what they were.
const FOOTING: [[i32; 3]; 3] = [[0, -60, 0], [5000, -60, 0], [4999, -60, 4]];

fn is_footing(finding: &Finding) -> bool {
    let Finding { packet, difference, .. } = finding;
    let ((None, Some(told)) | (Some(told), None)) = (&difference.java, &difference.rust) else {
        return false;
    };
    // Either all blocks of the step or one of them
    let places: Vec<[i32; 3]> =
        if difference.path == "[0]" { places(told).collect() } else { places(&difference.path).collect() };
    let is_near = |place: &[i32; 3]| {
        FOOTING.iter().any(|footing| place.iter().zip(footing).all(|(one, other)| (one - other).abs() <= 1))
    };
    *packet == "Blocks" && !places.is_empty() && places.iter().all(is_near)
}

/// All places like `[1 -60 2]` in a text
fn places(text: &str) -> impl Iterator<Item = [i32; 3]> + '_ {
    text.split('[').filter_map(|rest| {
        let numbers: Vec<i32> = rest.split_once(']')?.0.split(' ').map(str::parse).collect::<Result<_, _>>().ok()?;
        numbers.try_into().ok()
    })
}

/// How far something that is thrown flies in a tick, with a bit more
const FLIGHT: f32 = 0.75;
/// By how many degrees it turns
const FLIGHT_TURN: f32 = 6.0;

/// Both proxies move what flies on their own between the packets of the server, and so with a clock of their own. One
/// of them can be a tick ahead when it hits something, and shows everything about that a bit farther away.
pub fn without_flight(findings: Vec<Finding>) -> Vec<Finding> {
    let mut left: Vec<Finding> = Vec::new();
    for finding in findings {
        if !finding.step.contains(": flies") && !finding.step.contains(": ends") {
            left.push(finding);
            continue;
        }
        if is_near_in_flight(&finding) {
            continue;
        }
        let other = left.iter().position(|it| is_same_elsewhere(it, &finding));
        match other {
            Some(other) => {
                left.remove(other);
            }
            None => left.push(finding),
        }
    }
    left
}

fn is_near_in_flight(finding: &Finding) -> bool {
    let Finding { packet, difference, .. } = finding;
    let number = |side: &Option<String>| side.as_deref()?.parse::<f32>().ok();
    let (Some(java), Some(rust)) = (number(&difference.java), number(&difference.rust)) else {
        return false;
    };
    let apart = (java - rust).abs();
    let is_field = |names: [&str; 3]| names.iter().any(|name| difference.path.ends_with(name));
    *packet == "Entity"
        && (is_field(["].x", "].y", "].z"]) && apart <= FLIGHT
            || is_field(["].yaw", "].pitch", "].head_yaw"]) && apart.min(360.0 - apart) <= FLIGHT_TURN)
}

/// Whether one proxy tells the same as the other one, but not at the same place
fn is_same_elsewhere(one: &Finding, other: &Finding) -> bool {
    let is_from_java = |it: &Finding| match (&it.difference.java, &it.difference.rust) {
        (Some(_), None) => Some(true),
        (None, Some(_)) => Some(false),
        _ => None,
    };
    let (Some(first), Some(second)) = (is_from_java(one), is_from_java(other)) else {
        return false;
    };
    let is_same = (&one.step, &one.player, one.packet) == (&other.step, &other.player, other.packet);
    let (Some(one), Some(other)) = (place(&one.difference.path), place(&other.difference.path)) else {
        return false;
    };
    let distance = one.at.iter().zip(other.at).map(|(one, other)| (one - other).powi(2)).sum::<f32>().sqrt();
    first != second && is_same && (one.before, one.after) == (other.before, other.after) && distance <= FLIGHT
}

struct Place<'a> {
    before: &'a str,
    at: [f32; 3],
    after: &'a str,
}

fn place(path: &str) -> Option<Place<'_>> {
    let (before, rest) = path.split_once("Vector3f{")?;
    let (numbers, after) = rest.split_once('}')?;
    let mut at = [0.0; 3];
    for number in numbers.split(", ") {
        let (axis, value) = number.split_once(": ")?;
        *at.get_mut("xyz".find(axis)?)? = value.parse().ok()?;
    }
    Some(Place { before, at, after })
}

const SAME_WAYPOINT: &str = "the Java Geyser changes the waypoint after it is sent, but before it is written";
const LID: &str = "the server gives lids, doors and pistons a random pitch";
const TNT: &str = "it jumps in a random direction";
const STRIDER: &str = "those on lava can think, so they look around";
const SENSOR: &str = "the server gives sculk sensors a random pitch";
const HASH_MAP: &str = "the Java Geyser takes it out of a hash map";

/// Counts them, so that nobody forgets that they exist
#[derive(Default)]
pub struct Known {
    counts: BTreeMap<(&'static str, &'static str, &'static str, &'static str), usize>,
}

impl Known {
    pub fn is_known(&mut self, finding: &Finding) -> bool {
        if is_a_tick_apart(finding) {
            *self.counts.entry(("Entity", "", "", "one of the proxies is a tick ahead")).or_default() += 1;
            return true;
        }
        if is_footing(finding) {
            *self.counts.entry(("Blocks", "", "", "the server tells again where they stand")).or_default() += 1;
            return true;
        }
        let Finding { packet, step, difference, .. } = finding;
        let path = &difference.path;
        let is_it = |of: &str, part: &str, end: &str| of == *packet && path.contains(part) && path.ends_with(end);
        let everywhere = KNOWN.iter().find(|(of, part, end, _)| is_it(of, part, end)).copied();
        let known = everywhere.or_else(|| {
            let in_step = |it: &&(&str, &str, &str, &str, &str)| step.contains(it.1) && is_it(it.0, it.2, it.3);
            // What the Java Geyser says about an entity has to be right
            let is_missing = *packet != "Entity"
                || difference.java.is_none()
                || CHANCE.iter().any(|(named, part)| step.contains(named) && path.contains(part));
            if !is_missing {
                return None;
            }
            KNOWN_IN_STEP.iter().find(in_step).map(|(of, _, part, end, why)| (*of, *part, *end, *why))
        });
        known.is_some_and(|known| {
            *self.counts.entry(known).or_default() += 1;
            true
        })
    }

    pub fn report(&self) {
        for ((packet, part, end, why), count) in &self.counts {
            println!("{count} times {packet} {part} {end} may differ: {why}");
        }
    }
}
