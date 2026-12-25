//! The Java level events that only play a sound
//!
//! Ported from: org/geysermc/geyser/registry/loader/SoundEventsRegistryLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/loader/SoundEventsRegistryLoader.java

use std::collections::HashMap;

use bedrock_protocol_rs::packet::sound_events;
use bedrock_protocol_rs::types::LevelEvent;
use geyserite_protocol_java::data::level::LevelEventType;
use once_cell::sync::Lazy;
use serde::Deserialize;

use crate::translator::level::LevelEventTranslator;

/// An entry of effects.json
#[derive(Deserialize)]
#[serde(tag = "type")]
enum Effect {
    #[serde(rename = "soundLevel")]
    SoundLevel {
        name: String,
        #[serde(default)]
        data: i32,
    },
    #[serde(rename = "soundEvent")]
    SoundEvent {
        name: String,
        #[serde(default)]
        identifier: String,
        #[serde(rename = "extraData", default = "no_extra_data")]
        extra_data: i32,
    },
    #[serde(rename = "playSound")]
    PlaySound {
        name: String,
        #[serde(default = "one")]
        volume: f32,
        #[serde(default)]
        pitch_sub: bool,
        #[serde(default = "one")]
        pitch_mul: f32,
        #[serde(default)]
        pitch_add: f32,
        #[serde(default = "yes")]
        relative: bool,
    },
    /// Events without a sound on Bedrock, and records, which are translated in code
    #[serde(other)]
    Unmapped,
}

/// What Java uses if there is none
fn no_extra_data() -> i32 {
    -1
}

fn one() -> f32 {
    1.0
}

fn yes() -> bool {
    true
}

static SOUND_LEVEL_EVENTS: Lazy<HashMap<LevelEventType, LevelEventTranslator>> = Lazy::new(|| {
    let effects: HashMap<String, Effect> =
        serde_json::from_str(include_str!("../../../../resources/mappings/effects.json"))
            .expect("effects.json is valid");
    effects.into_iter().filter_map(|(name, effect)| translator(&name, effect)).collect()
});

fn translator(name: &str, effect: Effect) -> Option<(LevelEventType, LevelEventTranslator)> {
    let translator = match effect {
        Effect::SoundLevel { name, data } => {
            LevelEvent::value_of(&name).map(|event| LevelEventTranslator::SoundLevel { event, data })
        }
        Effect::SoundEvent { name, identifier, extra_data } => sound_events::value_of(&name)
            .map(|sound| LevelEventTranslator::SoundEvent { sound, identifier, extra_data }),
        Effect::PlaySound { name, volume, pitch_sub, pitch_mul, pitch_add, relative } => {
            Some(LevelEventTranslator::PlaySound {
                name,
                volume,
                pitch_sub,
                pitch_mul,
                pitch_add,
                relative,
            })
        }
        Effect::Unmapped => return None,
    };
    let mapping = LevelEventType::value_of(name).zip(translator);
    if mapping.is_none() {
        tracing::warn!("Failed to map sound effect {name}");
    }
    mapping
}

/// The `Registries.SOUND_LEVEL_EVENTS` of Java
pub fn sound_level_event(event: LevelEventType) -> Option<&'static LevelEventTranslator> {
    SOUND_LEVEL_EVENTS.get(&event)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_of_effects_json_is_known() {
        // 41 entries, of which the jukebox and three without a sound are not here
        assert_eq!(SOUND_LEVEL_EVENTS.len(), 37);
        assert_eq!(
            sound_level_event(LevelEventType::SOUND_DISPENSER_FAIL),
            Some(&LevelEventTranslator::SoundLevel { event: LevelEvent::SoundClickFail, data: 1200 })
        );
        assert_eq!(
            sound_level_event(LevelEventType::SOUND_BAT_LIFTOFF),
            Some(&LevelEventTranslator::SoundEvent {
                sound: sound_events::TAKEOFF,
                identifier: "minecraft:bat".to_string(),
                extra_data: -1,
            })
        );
        assert_eq!(sound_level_event(LevelEventType::SOUND_PLAY_JUKEBOX_SONG), None);
    }
}
