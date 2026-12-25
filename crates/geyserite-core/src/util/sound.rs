//! Sounds of Java and what Bedrock plays for them
//!
//! Ported from: org/geysermc/geyser/util/SoundUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/SoundUtils.java

use bedrock_protocol_rs::packet::{
    sound_events, LevelEventPacket, LevelSoundEventPacket, PlaySoundPacket,
};
use bedrock_protocol_rs::types::{LevelEvent, Vector3f};
use geyserite_protocol_java::data::Sound;

use crate::registry::{BlockRegistries, SoundMapping, SoundRegistries};
use crate::session::GeyserSession;

const JAVA_AIR_ID: i32 = 0;

/// Remove the "minecraft:" namespace prefix from a sound identifier
fn remove_minecraft_namespace(identifier: &str) -> &str {
    identifier.strip_prefix("minecraft:").unwrap_or(identifier)
}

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

/// The Bedrock sound event of a name like "bucket.fill.lava"
pub fn to_sound_event(sound: &str) -> Option<u32> {
    sound_events::value_of(&sound.to_uppercase().replace('.', "_"))
}

/// The name for a `PlaySoundPacket`, which is the one of Java for custom sounds
pub fn translate_play_sound(java_identifier: &str) -> String {
    let sound = remove_minecraft_namespace(java_identifier);
    match SoundRegistries::sounds().get(&sound.to_string()) {
        Some(SoundMapping { playsound: Some(playsound), .. }) => playsound,
        _ => {
            tracing::debug!("[PlaySound] No mapping for {java_identifier}; assuming custom.");
            sound.to_string()
        }
    }
}

/// Plays a sound for the Bedrock player
pub fn play_sound(
    session: &GeyserSession,
    java_sound: &Sound,
    position: Vector3f,
    volume: f32,
    pitch: f32,
) {
    let name = java_sound.name();
    let sound = remove_minecraft_namespace(&name);
    let Some(mapping) = SoundRegistries::sounds().get(&sound.to_string()) else {
        tracing::debug!("[Builtin] Sound mapping for {sound} not found; assuming custom.");
        session.send_packet(&PlaySoundPacket::new(sound, position, volume, pitch));
        return;
    };

    // Preferred, because volume and pitch only work with this one
    if let Some(playsound) = mapping.playsound {
        let pitch = pitch * mapping.pitch_adjust;
        session.send_packet(&PlaySoundPacket::new(playsound, position, volume, pitch));
        return;
    }
    let bedrock = mapping.bedrock.as_deref().unwrap_or_default();
    if mapping.level_event {
        match LevelEvent::value_of(bedrock) {
            Some(event) => {
                session.send_packet(&LevelEventPacket::new(event.id(), position, 0));
            }
            None => tracing::error!("Sound {sound} has the unknown level event {bedrock}"),
        }
        return;
    }
    let Some(event) = to_sound_event(bedrock).or_else(|| to_sound_event(sound)) else {
        tracing::debug!("[Builtin] Sound {sound} with the mapping {bedrock} is no level sound");
        return;
    };

    let mut identifier = mapping.identifier;
    let mut extra_data = mapping.extra_data;
    if event == sound_events::NOTE {
        // Java's pitch is 2^(note/12) with notes from -12 to 12. Bedrock has a number for each
        // type of note block, to which the note is added.
        let note = (f64::from(pitch).log2() * 12.0 + 0.5).floor() as i64;
        extra_data += note as i32 + 12;
    } else if event == sound_events::PLACE && extra_data == -1 {
        // The identifier of these is the Java block that is placed
        if identifier == ":" {
            tracing::debug!("The sound {sound} has no block");
        } else {
            let java_id = BlockRegistries::java_block_state_identifier_to_id()
                .get()
                .and_then(|ids| ids.get(&identifier).copied())
                .unwrap_or(JAVA_AIR_ID);
            extra_data = session.bedrock_block_id(java_id) as i32;
        }
        identifier = ":".to_string();
    }
    session.send_packet(
        &LevelSoundEventPacket::new(event, position)
            .with_identifier(identifier)
            .with_extra_data(extra_data),
    );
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

    const POSITION: Vector3f = Vector3f { x: 1.0, y: 2.0, z: 3.0 };

    fn java_block(identifier: &str) -> i32 {
        BlockRegistries::java_block_state_identifier_to_id().get().unwrap()[identifier]
    }

    async fn session() -> GeyserSession {
        SoundRegistries::load();
        GeyserSession::for_test().await
    }

    fn play(session: &GeyserSession, name: &str, pitch: f32) {
        let sound = Sound::Custom { name: name.to_string(), range: None };
        play_sound(session, &sound, POSITION, 0.5, pitch);
    }

    #[tokio::test]
    async fn sounds_with_a_name_keep_volume_and_pitch() {
        let session = session().await;
        for (java, bedrock) in [
            ("minecraft:entity.pig.death", "mob.pig.death"),
            ("custom:sound", "custom:sound"),
            ("minecraft:not_in_the_game", "not_in_the_game"),
        ] {
            play(&session, java, 1.5);
            assert_eq!(
                session.take_sent::<PlaySoundPacket>(),
                [PlaySoundPacket::new(bedrock, POSITION, 0.5, 1.5)]
            );
            assert_eq!(translate_play_sound(java), bedrock);
        }
    }

    #[tokio::test]
    async fn other_sounds_are_level_sounds() {
        let session = session().await;
        let level_sound = |name, pitch| {
            play(&session, name, pitch);
            let mut sent = session.take_sent::<LevelSoundEventPacket>();
            assert_eq!(sent.len(), 1, "{name}");
            let sent = sent.remove(0);
            (sent.sound, sent.identifier, sent.extra_data)
        };
        assert_eq!(level_sound("block.anvil.fall", 1.0), (sound_events::FALL, ":".to_string(), -1));
        crate::registry::Registries::load();
        let cobweb = session.bedrock_block_id(java_block("minecraft:cobweb")) as i32;
        assert_ne!(cobweb, 0);
        assert_eq!(
            level_sound("block.cobweb.place", 1.0),
            (sound_events::PLACE, ":".to_string(), cobweb)
        );

        // No sound of the mappings is a note at the moment. The lowest and the highest note:
        for (pitch, note) in [(0.5, 1024), (1.0, 1024 + 12), (2.0, 1024 + 24)] {
            let (java, bedrock) = ("test.note".to_string(), Some("NOTE".to_string()));
            let mapping = SoundMapping::new(java.clone(), bedrock, None, 1024, None, false, 1.0);
            SoundRegistries::sounds().register(java, mapping);
            assert_eq!(level_sound("test.note", pitch), (sound_events::NOTE, ":".to_string(), note));
        }
    }

    #[tokio::test]
    async fn item_frames_are_level_events() {
        let session = session().await;
        play(&session, "entity.item_frame.place", 1.0);
        let sent = session.take_sent::<LevelEventPacket>();
        assert_eq!(sent[0].event_type, LevelEvent::SoundItemframePlace.id());
    }

    #[test]
    fn every_bedrock_name_of_the_mappings_exists() {
        SoundRegistries::load();
        let unknown: Vec<String> = SoundRegistries::sounds()
            .iter_keys()
            .into_iter()
            .filter(|java| {
                let mapping = SoundRegistries::sounds().get(java).unwrap();
                mapping.bedrock.is_some_and(|bedrock| {
                    let known = if mapping.level_event {
                        LevelEvent::value_of(&bedrock).is_some()
                    } else {
                        to_sound_event(&bedrock).is_some()
                    };
                    !known && mapping.playsound.is_none()
                })
            })
            .collect();
        assert!(unknown.is_empty(), "{unknown:?}");
    }
}
