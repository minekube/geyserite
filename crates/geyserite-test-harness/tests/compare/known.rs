//! Differences that are meant to be there

use std::collections::BTreeMap;

use geyserite_test_harness::compare::Finding;

/// The packet, a part of the path of the field, and why it may differ
const KNOWN: [(&str, &str, &str); 16] = [
    ("CameraPresets", "follow_orbit", LATER),
    ("CameraPresets", "fixed_boom", LATER),
    ("CameraPresets", "geysermc:spectator", LATER),
    ("PlayerList", ".color", "later versions of Geyser always send light gray, no client of today shows it"),
    ("ServerToClientHandshake", ".jwt", "has a new key for each player"),
    ("StartGame", ".world_template_id", "is random"),
    ("StartGame", ".vanilla_block_data.block_id", HASH_MAP),
    ("StartGame", ".nbt.properties order", HASH_MAP),
    ("ItemComponent", "geyser_custom:", HASH_MAP),
    ("SyncEntityProperty", "sulfur_cube_archetype\"].enum order", HASH_MAP),
    ("PlaySound", "ambient.weather.", "the pitch of thunder is random"),
    ("PlaySound", "chest", LID),
    ("PlaySound", "block.barrel.", LID),
    ("PlaySound", "random.shulkerbox", LID),
    ("SpawnParticleEffect", "minecraft:glow_particle\"", COLOR),
    ("SpawnParticleEffect", "minecraft:wax_particle\"", COLOR),
];
const COLOR: &str = "has one of two colors at random";
const LID: &str = "the server gives lids a random pitch";
const LATER: &str = "comes from a later version of Geyser";
const HASH_MAP: &str = "the Java Geyser takes it out of a hash map";

/// Counts them, so that nobody forgets that they exist
#[derive(Default)]
pub struct Known {
    counts: BTreeMap<(&'static str, &'static str, &'static str), usize>,
}

impl Known {
    pub fn is_known(&mut self, finding: &Finding) -> bool {
        let known = KNOWN.iter().find(|(packet, path, _)| *packet == finding.packet && finding.difference.path.contains(path));
        known.is_some_and(|known| {
            *self.counts.entry(*known).or_default() += 1;
            true
        })
    }

    pub fn report(&self) {
        for ((packet, path, why), count) in &self.counts {
            println!("{count} times {packet}{path} may differ: {why}");
        }
    }
}
