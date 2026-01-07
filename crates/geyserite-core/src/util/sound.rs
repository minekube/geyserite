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

/// Convert a sound name to a Bedrock sound event ID
///
/// Attempts to convert a sound name like "entity.player.hurt" to
/// a sound event constant
pub fn to_sound_event(sound: &str) -> Option<u32> {
    use bedrock_protocol_rs::packet::sound_events;

    // Convert sound name to enum variant format:
    // "entity.player.hurt" -> "ENTITY_PLAYER_HURT"
    let enum_name = sound.to_uppercase().replace('.', "_");

    // Try to match against known sound events
    // This is a simplified implementation - in practice, you'd want a complete mapping
    match enum_name.as_str() {
        // Common sounds
        "HIT" => Some(sound_events::HIT),
        "STEP" => Some(sound_events::STEP),
        "BREAK" => Some(sound_events::BREAK),
        "PLACE" => Some(sound_events::PLACE),
        "FALL" => Some(sound_events::FALL),
        "SPLASH" => Some(sound_events::SPLASH),
        "FIZZ" => Some(sound_events::FIZZ),
        "SWIM" => Some(sound_events::SWIM),
        "DRINK" => Some(sound_events::DRINK),
        "EAT" => Some(sound_events::EAT),
        "THROW" => Some(sound_events::THROW),
        "SHOOT" => Some(sound_events::SHOOT),
        "DEATH" => Some(sound_events::DEATH),
        "HURT" => Some(sound_events::HURT),
        "NOTE" => Some(sound_events::NOTE),
        "EXPLODE" => Some(sound_events::EXPLODE),
        "AMBIENT" => Some(sound_events::AMBIENT),
        "JUMP" => Some(sound_events::JUMP),
        "LAND" => Some(sound_events::LAND),
        "ATTACK" => Some(sound_events::ATTACK),
        "BOW" => Some(sound_events::BOW),
        "PORTAL" => Some(sound_events::PORTAL),
        "THUNDER" => Some(sound_events::THUNDER),
        "CHEST_OPEN" => Some(sound_events::CHEST_OPEN),
        "CHEST_CLOSED" => Some(sound_events::CHEST_CLOSED),
        "DOOR_OPEN" => Some(sound_events::DOOR_OPEN),
        "DOOR_CLOSE" => Some(sound_events::DOOR_CLOSE),
        "LEVEL_UP" => Some(sound_events::LEVELUP),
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
    use bedrock_protocol_rs::packet::{PlaySoundPacket, Vector3f};

    // New packet uses world coordinates directly
    let packet = PlaySoundPacket {
        sound: sound_name.to_string(),
        position: Vector3f {
            x: position.x,
            y: position.y,
            z: position.z,
        },
        volume,
        pitch,
    };

    session.send_packet(&packet);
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
    event: u32,
    position: vek::Vec3<f32>,
    identifier: &str,
    mut extra_data: i32,
    pitch: f32,
) {
    use bedrock_protocol_rs::packet::{LevelSoundEventPacket, Vector3f, sound_events};

    // Special handling for NOTE sounds
    if event == sound_events::NOTE {
        // Minecraft Wiki: 2^(x/12) = Java pitch where x is -12 to 12
        // Convert Java pitch to Bedrock note value
        let note_offset = ((pitch.log2() * 12.0).round() as i32) + 12;
        extra_data += note_offset;
    }

    let pos = Vector3f::new(position.x, position.y, position.z);
    let mut packet = LevelSoundEventPacket::new(event, pos)
        .with_extra_data(extra_data)
        .with_identifier(identifier);

    // Set baby mob and global flags
    packet.baby_sound = false;
    packet.relative_volume_disabled = false;

    session.send_packet(&packet);
}
