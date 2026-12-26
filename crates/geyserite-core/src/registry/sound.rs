//! What Bedrock plays for the sounds of Java
//!
//! Ported from: org/geysermc/geyser/registry/loader/SoundRegistryLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/loader/SoundRegistryLoader.java

use super::r#type::SoundMapping;
use crate::tables::Parts;

/// Made from `sounds.json`
static TABLE: Parts = Parts::new(include_bytes!("../../tables/sounds.bin"));

/// The parts of the table
mod part {
    /// The names of Java, sorted, with their namespace
    pub const NAMES: usize = 0;
    /// The name of Bedrock for each of them
    pub const SOUNDS: usize = 1;
    /// For the few with factors: the number of the sound, then the bits of the volume and of the pitch
    pub const FACTORS: usize = 2;
}

pub struct SoundRegistries;

impl SoundRegistries {
    /// By the identifier of Java, with its namespace
    pub fn sound(java: &str) -> Option<SoundMapping> {
        let index = TABLE.parts(part::NAMES).find(java)?;
        let mut mapping = SoundMapping::new(TABLE.parts(part::SOUNDS).text(index));
        let factors = TABLE.numbers::<4>(part::FACTORS);
        if let Some(at) = (0..factors.len()).step_by(3).find(|at| factors.at(*at) == index) {
            [mapping.volume, mapping.pitch] = [1, 2].map(|next| f32::from_bits(factors.at(at + next) as u32));
        }
        Some(mapping)
    }

    pub fn load() {
        tracing::debug!("Loaded {} sound mappings", TABLE.parts(part::NAMES).len());
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use geyserite_protocol_java::data::Sound;
    use serde_json::Value;

    use super::*;
    use crate::tables::making;

    fn sounds_of_the_mappings() -> BTreeMap<String, SoundMapping> {
        let json: BTreeMap<String, Value> =
            serde_json::from_str(&crate::resources::text("mappings/sounds.json")).unwrap();
        json.into_iter()
            .map(|(name, json)| {
                let mapping = SoundMapping::read(&json).unwrap_or_else(|| panic!("bad mapping of {name}: {json}"));
                (name, mapping)
            })
            .collect()
    }

    #[test]
    fn sounds_table_fits() {
        let sounds = sounds_of_the_mappings();
        let factors = sounds.values().enumerate().filter(|(_, sound)| (sound.volume, sound.pitch) != (1.0, 1.0));
        let factors = factors.flat_map(|(index, sound)| {
            [index, sound.volume.to_bits() as usize, sound.pitch.to_bits() as usize]
        });
        // In the order of `part`
        let table = making::parts([
            making::sorted_parts(sounds.keys()),
            making::parts(sounds.values().map(|sound| sound.sound.as_bytes())),
            making::numbers::<4>(factors),
        ]);
        making::check("sounds.bin", include_bytes!("../../tables/sounds.bin"), &table);
    }

    #[test]
    fn every_sound_is_the_one_of_the_mappings() {
        let sounds = sounds_of_the_mappings();
        assert_eq!(sounds.len(), 2042);
        for (name, mapping) in &sounds {
            assert_eq!(SoundRegistries::sound(name).as_ref(), Some(mapping), "{name}");
        }
        for unknown in ["", "entity.pig.death", "minecraft:entity.pig", "minecraft:zzz"] {
            assert_eq!(SoundRegistries::sound(unknown), None, "{unknown}");
        }
        let evoker = SoundMapping { volume: 0.6, pitch: 1.8, ..SoundMapping::new("mob.evocation_illager.cast_spell") };
        assert_eq!(SoundRegistries::sound("minecraft:entity.parrot.imitate.evoker"), Some(evoker));
    }

    /// The ids of the sounds and the mappings have to be of the same Java version
    #[test]
    fn the_mappings_are_for_the_sounds_of_the_protocol() {
        let mut names: Vec<String> =
            (0..).map_while(|id| Sound::Builtin(id).builtin_name().map(|name| format!("minecraft:{name}"))).collect();
        assert_eq!(names.len(), 2049);
        names.sort();
        let sounds = sounds_of_the_mappings();
        let unknown: Vec<_> = sounds.keys().filter(|name| names.binary_search(name).is_err()).collect();
        assert!(unknown.is_empty(), "{unknown:?}");
    }
}
