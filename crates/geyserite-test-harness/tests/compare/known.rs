//! Differences that are meant to be there

use std::collections::BTreeMap;

use geyserite_test_harness::compare::Finding;

/// The packet, a part of the path of the field, the end of this path, and why it may differ
const KNOWN: [(&str, &str, &str, &str); 25] = [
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
];
const SAME_WAYPOINT: &str = "the Java Geyser changes the waypoint after it is sent, but before it is written";
const LID: &str = "the server gives lids, doors and pistons a random pitch";
const TNT: &str = "it jumps in a random direction";
const HASH_MAP: &str = "the Java Geyser takes it out of a hash map";

/// Counts them, so that nobody forgets that they exist
#[derive(Default)]
pub struct Known {
    counts: BTreeMap<(&'static str, &'static str, &'static str, &'static str), usize>,
}

impl Known {
    pub fn is_known(&mut self, finding: &Finding) -> bool {
        let Finding { packet, difference, .. } = finding;
        let path = &difference.path;
        let known = KNOWN.iter().find(|(of, part, end, _)| of == packet && path.contains(part) && path.ends_with(end));
        known.is_some_and(|known| {
            *self.counts.entry(*known).or_default() += 1;
            true
        })
    }

    pub fn report(&self) {
        for ((packet, part, end, why), count) in &self.counts {
            println!("{count} times {packet} {part} {end} may differ: {why}");
        }
    }
}
