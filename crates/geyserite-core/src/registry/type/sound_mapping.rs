//! What Bedrock plays for a sound of Java
//!
//! Ported from: org/geysermc/geyser/registry/type/SoundMapping.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/type/SoundMapping.java

use std::borrow::Cow;

/// An entry of `sounds.json`
#[derive(Debug, Clone, PartialEq)]
pub struct SoundMapping {
    /// The name for a `PlaySoundPacket`
    pub sound: Cow<'static, str>,
    /// The volume and the pitch of the server are multiplied with these
    pub volume: f32,
    pub pitch: f32,
}

impl SoundMapping {
    pub fn new(sound: impl Into<Cow<'static, str>>) -> Self {
        Self { sound: sound.into(), volume: 1.0, pitch: 1.0 }
    }

    /// Reads an entry of `sounds.json`, which only the tests need: they make `tables/sounds.bin` of it.
    /// `None` if this is neither the name of a sound nor an object with one
    #[cfg(test)]
    pub fn read(json: &serde_json::Value) -> Option<Self> {
        if let Some(sound) = json.as_str() {
            return Some(Self::new(sound.to_string()));
        }
        let factor = |key| json.get(key).map_or(Some(1.0), |factor| Some(factor.as_f64()? as f32));
        Some(Self {
            sound: json.get("play_sound")?.as_str()?.to_string().into(),
            volume: factor("volume")?,
            pitch: factor("pitch")?,
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_sound_is_a_name_or_an_object() {
        assert_eq!(SoundMapping::read(&json!("mob.pig.death")), Some(SoundMapping::new("mob.pig.death")));
        let fuse = |volume, pitch| Some(SoundMapping { volume, pitch, ..SoundMapping::new("random.fuse") });
        assert_eq!(SoundMapping::read(&json!({"play_sound": "random.fuse", "pitch": 0.5})), fuse(1.0, 0.5));
        assert_eq!(SoundMapping::read(&json!({"play_sound": "random.fuse", "volume": 2})), fuse(2.0, 1.0));
        for bad in [json!(3), json!({"pitch": 0.5}), json!({"play_sound": "a", "pitch": "high"})] {
            assert_eq!(SoundMapping::read(&bad), None, "{bad}");
        }
    }
}
