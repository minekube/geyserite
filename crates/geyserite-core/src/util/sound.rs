//! Sounds of Java and what Bedrock plays for them
//!
//! Ported from: org/geysermc/geyser/util/SoundUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/SoundUtils.java

use std::borrow::Cow;

use bedrock_protocol_rs::packet::{LevelSoundEventPacket, PlaySoundPacket, SoundAttachOptions};
use bedrock_protocol_rs::types::Vector3f;

use crate::registry::r#type::SoundMapping;
use crate::registry::SoundRegistries;
use crate::session::{EntityRef, GeyserSession};
use crate::util::with_namespace;

/// Read a sound event identifier from NBT data
///
/// The sound event can be either:
/// - A string directly (the sound ID)
/// - An NBT map with a "sound_id" string field
///
/// Returns an empty string if the sound event cannot be read.
///
/// Ported from: SoundUtils.readSoundEvent() in Java
pub fn read_sound_event(data: &nbtx::Value, context: &str) -> String {
    use nbtx::Value;

    // Look for "sound_event" field in the NBT data
    let sound_event = match data {
        Value::Compound(map) => map.get("sound_event"),
        _ => {
            tracing::debug!("Expected compound NBT for sound event in {}", context);
            return String::new();
        }
    };

    match sound_event {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Compound(map)) => {
            // Get sound_id from the nested compound
            if let Some(Value::String(sound_id)) = map.get("sound_id") {
                sound_id.clone()
            } else {
                tracing::debug!("Sound event for {} had no sound_id string", context);
                String::new()
            }
        }
        Some(other) => {
            tracing::debug!(
                "Sound event for {} was of an unexpected type! Expected string or NBT map, got {:?}",
                context,
                other
            );
            String::new()
        }
        None => {
            tracing::debug!("No sound_event field found for {}", context);
            String::new()
        }
    }
}

/// What Bedrock plays for a sound of Java. Custom sounds have the same name in the resource pack.
pub fn translate_sound_event(java: &str) -> Cow<'static, SoundMapping> {
    let java = with_namespace(java);
    match SoundRegistries::sounds().get(java.as_ref()) {
        Some(mapping) => Cow::Borrowed(mapping),
        None => {
            tracing::debug!("[PlaySound] Defaulting to sound server gave us for {java}");
            Cow::Owned(SoundMapping::new(java.strip_prefix("minecraft:").unwrap_or(&java)))
        }
    }
}

pub fn translate_play_sound(java: &str, position: Vector3f, volume: f32, pitch: f32) -> PlaySoundPacket {
    let mapping = translate_sound_event(java);
    PlaySoundPacket::new(mapping.sound.as_str(), position, volume * mapping.volume, pitch * mapping.pitch)
}

/// Plays a sound of Java for the player
pub fn play_sound(session: &GeyserSession, java: &str, position: Vector3f, volume: f32, pitch: f32) {
    session.send_packet(&translate_play_sound(java, position, volume, pitch));
}

/// Plays a sound of Java that follows the entity, if the client can do that
pub fn play_entity_sound(session: &GeyserSession, java: &str, entity: &EntityRef, volume: f32, pitch: f32) {
    let position = entity.bedrock_position(session).into();
    session.send_packet(&PlaySoundPacket {
        sound_attach_options: Some(SoundAttachOptions { runtime_entity_id: entity.base().geyser_id() }),
        ..translate_play_sound(java, position, volume, pitch)
    });
}

/// `GeyserSession.playSoundEvent` of Java. `sound` is an id of `sound_events`.
pub fn play_sound_event(session: &GeyserSession, sound: u32, position: Vector3f) {
    session.send_packet(
        &LevelSoundEventPacket::new(sound, position).with_identifier(":").with_extra_data(-1),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn sounds_have_the_volume_and_pitch_of_the_mapping() {
        let position = Vector3f::new(1.0, 2.0, 3.0);
        let session = GeyserSession::for_test().await;
        for (java, bedrock, volume, pitch) in [
            ("minecraft:entity.pig.death", "mob.pig.death", 0.5, 1.5),
            // Builtin sounds come without a namespace
            ("entity.pig.death", "mob.pig.death", 0.5, 1.5),
            ("entity.parrot.imitate.evoker", "mob.evocation_illager.cast_spell", 0.5 * 0.6, 1.5 * 1.8),
            ("custom:sound", "custom:sound", 0.5, 1.5),
            ("minecraft:not_in_the_game", "not_in_the_game", 0.5, 1.5),
        ] {
            play_sound(&session, java, position, 0.5, 1.5);
            let expected = PlaySoundPacket::new(bedrock, position, volume, pitch);
            assert_eq!(session.take_sent::<PlaySoundPacket>(), [expected], "{java}");
        }
    }
}
