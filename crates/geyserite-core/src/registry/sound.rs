//! What Bedrock plays for the sounds of Java
//!
//! Ported from: org/geysermc/geyser/registry/loader/SoundRegistryLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/loader/SoundRegistryLoader.java

use std::collections::HashMap;
use std::sync::LazyLock;

use serde_json::Value;

use super::r#type::SoundMapping;

static SOUNDS: LazyLock<HashMap<String, SoundMapping>> = LazyLock::new(|| {
    let json: HashMap<String, Value> =
        serde_json::from_str(&crate::resources::text("mappings/sounds.json")).expect("sounds.json is valid");
    json.into_iter()
        .map(|(name, json)| {
            let mapping = SoundMapping::read(&json).unwrap_or_else(|| panic!("bad mapping of {name}: {json}"));
            (name, mapping)
        })
        .collect()
});

pub struct SoundRegistries;

impl SoundRegistries {
    /// By the identifiers of Java, with their namespace
    pub fn sounds() -> &'static HashMap<String, SoundMapping> {
        &SOUNDS
    }

    /// Like Java, we don't start if we don't understand the mappings
    pub fn load() {
        tracing::debug!("Loaded {} sound mappings", SOUNDS.len());
    }
}

#[cfg(test)]
mod tests {
    use geyserite_protocol_java::data::Sound;

    use super::*;

    #[test]
    fn sounds_json_is_understood() {
        assert_eq!(SOUNDS.len(), 2042);
        assert_eq!(SOUNDS["minecraft:entity.pig.death"], SoundMapping::new("mob.pig.death"));
        let evoker = SoundMapping { volume: 0.6, pitch: 1.8, ..SoundMapping::new("mob.evocation_illager.cast_spell") };
        assert_eq!(SOUNDS["minecraft:entity.parrot.imitate.evoker"], evoker);
    }

    /// The ids of the sounds and the mappings have to be of the same Java version
    #[test]
    fn the_mappings_are_for_the_sounds_of_the_protocol() {
        let mut names: Vec<String> =
            (0..).map_while(|id| Sound::Builtin(id).builtin_name().map(|name| format!("minecraft:{name}"))).collect();
        assert_eq!(names.len(), 2049);
        names.sort();
        let unknown: Vec<_> = SOUNDS.keys().filter(|name| names.binary_search(name).is_err()).collect();
        assert!(unknown.is_empty(), "{unknown:?}");
    }
}
