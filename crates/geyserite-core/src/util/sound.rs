//! Sound utilities
//!
//! Ported from: org/geysermc/geyser/util/SoundUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/SoundUtils.java
//!
//! Utility functions for translating sounds between Java and Bedrock.

use geyserite_protocol_java::data::Sound;

use crate::registry::SoundRegistries;
use crate::session::GeyserSession;

/// Remove the "minecraft:" namespace prefix from a sound identifier
fn remove_minecraft_namespace(identifier: &str) -> &str {
    identifier.strip_prefix("minecraft:").unwrap_or(identifier)
}

/// Convert a sound name to a Bedrock LevelSoundEventType
///
/// Attempts to convert a sound name like "entity.player.hurt" to
/// a LevelSoundEventType enum variant like "ENTITY_PLAYER_HURT"
pub fn to_sound_event(sound: &str) -> Option<bedrockrs_proto::v786::enums::LevelSoundEventType> {
    // Convert sound name to enum variant format:
    // "entity.player.hurt" -> "ENTITY_PLAYER_HURT"
    let enum_name = sound.to_uppercase().replace('.', "_");

    // Try to match against known sound events
    // This is a simplified implementation - in practice, you'd want a complete mapping
    match enum_name.as_str() {
        // Common sounds
        "HIT" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::Hit),
        "STEP" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::Step),
        "BREAK" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::Break),
        "PLACE" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::Place),
        "FALL" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::Fall),
        "SPLASH" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::Splash),
        "FIZZ" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::Fizz),
        "SWIM" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::Swim),
        "DRINK" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::Drink),
        "EAT" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::Eat),
        "THROW" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::Throw),
        "SHOOT" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::Shoot),
        "DEATH" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::Death),
        "HURT" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::Hurt),
        "NOTE" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::Note),
        "EXPLODE" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::Explode),
        "AMBIENT" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::Ambient),
        "JUMP" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::Jump),
        "LAND" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::Land),
        "ATTACK" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::Attack),
        "BOW" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::Bow),
        "PORTAL" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::Portal),
        "THUNDER" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::Thunder),
        "CHEST_OPEN" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::ChestOpen),
        "CHEST_CLOSED" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::ChestClosed),
        "DOOR_OPEN" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::DoorOpen),
        "DOOR_CLOSE" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::DoorClose),
        "LEVEL_UP" => Some(bedrockrs_proto::v786::enums::LevelSoundEventType::LevelUp),
        _ => None,
    }
}

/// Translate a Java sound identifier to its Bedrock PlaySound equivalent
///
/// Returns the Bedrock sound identifier to use with PlaySoundPacket
pub fn translate_play_sound(java_identifier: &str) -> String {
    let sound_identifier = remove_minecraft_namespace(java_identifier);

    // Look up in the sound registry
    if let Some(mapping) = SoundRegistries::sounds().get(&sound_identifier.to_string()) {
        if let Some(ref playsound) = mapping.playsound {
            return playsound.clone();
        }
    }

    // No mapping found, return the original identifier
    // This allows custom sounds to pass through
    tracing::debug!("[PlaySound] No mapping for {}, using original", java_identifier);
    sound_identifier.to_string()
}

/// Play a sound for a Bedrock client
///
/// Translates a Java sound to its Bedrock equivalent and sends the appropriate packet.
/// May send a PlaySoundPacket, LevelEventPacket, or LevelSoundEventPacket depending
/// on the sound mapping.
pub fn play_sound(
    session: &GeyserSession,
    java_sound: &Sound,
    position: vek::Vec3<f32>,
    volume: f32,
    pitch: f32,
) {
    let sound_name = match java_sound {
        Sound::Builtin(id) => {
            // For builtin sounds, we'd ideally look up the name from a registry
            // For now, use the ID as a placeholder
            format!("builtin.{}", id)
        }
        Sound::Custom { name, .. } => name.clone(),
    };

    let sound_identifier = remove_minecraft_namespace(&sound_name);

    // Look up the sound mapping
    let mapping = SoundRegistries::sounds().get(&sound_identifier.to_string());

    match mapping {
        None => {
            // No mapping found - assume custom sound, send as PlaySound
            tracing::debug!("[Builtin] Sound mapping for {} not found; assuming custom.", sound_identifier);
            send_play_sound_packet(session, sound_identifier, position, volume, pitch);
        }
        Some(mapping) => {
            // Check if we should use PlaySound
            if let Some(ref playsound) = mapping.playsound {
                let adjusted_pitch = pitch * mapping.pitch_adjust;
                send_play_sound_packet(session, playsound, position, volume, adjusted_pitch);
                return;
            }

            // Check if this is a level event
            if mapping.level_event {
                send_level_event_packet(session, &mapping.bedrock.clone().unwrap_or_default(), position);
                return;
            }

            // Try to send as LevelSoundEvent
            let bedrock_sound = mapping.bedrock.as_deref().unwrap_or(sound_identifier);
            let sound_event = to_sound_event(bedrock_sound)
                .or_else(|| to_sound_event(sound_identifier));

            if let Some(event) = sound_event {
                send_level_sound_event_packet(
                    session,
                    event,
                    position,
                    &mapping.identifier,
                    mapping.extra_data,
                    pitch,
                );
            } else {
                tracing::debug!(
                    "[Builtin] Sound for '{}' to '{}' was not mappable to LevelSoundEvent",
                    sound_identifier,
                    bedrock_sound
                );
            }
        }
    }
}

/// Send a PlaySoundPacket to the Bedrock client
fn send_play_sound_packet(
    session: &GeyserSession,
    sound_name: &str,
    position: vek::Vec3<f32>,
    volume: f32,
    pitch: f32,
) {
    use bedrockrs_proto::v786::packets::PlaySoundPacket;
    use bedrockrs_proto::v786::types::NetworkBlockPosition;
    use bedrockrs_proto::v786::GamePackets;

    let packet = PlaySoundPacket {
        name: sound_name.to_string(),
        position: NetworkBlockPosition {
            x: (position.x * 8.0) as i32,
            y: (position.y * 8.0) as u32,
            z: (position.z * 8.0) as i32,
        },
        volume,
        pitch,
    };

    session.queue_upstream_packet(GamePackets::PlaySound(packet));
}

/// Send a LevelEventPacket for a sound (used for some special sounds)
fn send_level_event_packet(
    session: &GeyserSession,
    event_name: &str,
    position: vek::Vec3<f32>,
) {
    // LevelEvent sounds are less common - this is a simplified implementation
    // In practice, you'd map event_name to LevelEvent enum variants
    tracing::debug!(
        "[LevelEvent] Sending level event {} at {:?}",
        event_name,
        position
    );

    // TODO: Implement full LevelEvent packet support
    // For now, fall back to PlaySound
    send_play_sound_packet(session, event_name, position, 1.0, 1.0);
}

/// Send a LevelSoundEventPacket to the Bedrock client
fn send_level_sound_event_packet(
    session: &GeyserSession,
    event: bedrockrs_proto::v786::enums::LevelSoundEventType,
    position: vek::Vec3<f32>,
    identifier: &str,
    mut extra_data: i32,
    pitch: f32,
) {
    use bedrockrs_proto::v786::packets::LevelSoundEventPacket;
    use bedrockrs_proto::v786::enums::LevelSoundEventType;
    use bedrockrs_proto::v786::GamePackets;

    // Special handling for NOTE sounds
    if matches!(event, LevelSoundEventType::Note) {
        // Minecraft Wiki: 2^(x/12) = Java pitch where x is -12 to 12
        // Convert Java pitch to Bedrock note value
        let note_offset = ((pitch.log2() * 12.0).round() as i32) + 12;
        extra_data += note_offset;
    }

    let packet = LevelSoundEventPacket {
        event_id: event,
        position,
        data: extra_data,
        actor_identifier: identifier.to_string(),
        is_baby_mob: false,
        is_global: false,
        entity_unique_id: 0, // Not entity-specific
    };

    session.queue_upstream_packet(GamePackets::LevelSoundEvent(packet));
}
