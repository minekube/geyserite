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
            // For builtin sounds, use the ID to construct a name.
            // The sound registry maps these to actual Bedrock sound names.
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
    use bedrock_protocol_rs::packet::{PlaySoundPacket};
        use bedrock_protocol_rs::types::Vector3f;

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
///
/// Maps the event name to a Bedrock level event ID and sends the packet.
fn send_level_event_packet(
    session: &GeyserSession,
    event_name: &str,
    position: vek::Vec3<f32>,
) {
    use bedrock_protocol_rs::packet::{level_events, LevelEventPacket};
        use bedrock_protocol_rs::types::Vector3f;

    // Map event name to Bedrock level event ID
    let event_id = match event_name.to_uppercase().replace('.', "_").as_str() {
        // Particle events
        "PARTICLE_DESTROY_BLOCK" | "DESTROY_BLOCK" => level_events::PARTICLE_DESTROY_BLOCK,
        "PARTICLE_CRACK_BLOCK" | "PUNCH_BLOCK" => level_events::PARTICLE_CRACK_BLOCK,
        "PARTICLE_EVAPORATE" | "EVAPORATE" => level_events::PARTICLE_EVAPORATE,
        "PARTICLE_EVAPORATE_WATER" => level_events::PARTICLE_EVAPORATE_WATER,
        "PARTICLE_EYE_OF_ENDER_DEATH" => level_events::PARTICLE_EYE_OF_ENDER_DEATH,
        "PARTICLE_MOB_BLOCK_SPAWN" => level_events::PARTICLE_MOB_BLOCK_SPAWN,
        "PARTICLE_CROP_GROWTH" | "BONE_MEAL" => level_events::PARTICLE_CROP_GROWTH,
        "PARTICLE_SHOOT" | "SMOKE" => level_events::PARTICLE_SHOOT,
        "PARTICLE_POTION_SPLASH" => level_events::PARTICLE_POTION_SPLASH,
        "PARTICLE_EXPLOSION" | "EXPLOSION" => level_events::PARTICLE_EXPLOSION,
        "PARTICLE_DRAGON_DESTROY_BLOCK" => level_events::PARTICLE_DRAGON_DESTROY_BLOCK,
        "PARTICLE_WAX_ON" => level_events::PARTICLE_WAX_ON,
        "PARTICLE_WAX_OFF" => level_events::PARTICLE_WAX_OFF,
        "PARTICLE_SCRAPE" => level_events::PARTICLE_SCRAPE,
        "PARTICLE_ELECTRIC_SPARK" => level_events::PARTICLE_ELECTRIC_SPARK,
        "PARTICLE_DRIPSTONE_DRIP" => level_events::PARTICLE_DRIPSTONE_DRIP,
        // Animation events
        "ANIMATION_SPAWN_COBWEB" => level_events::ANIMATION_SPAWN_COBWEB,
        "ANIMATION_VAULT_ACTIVATE" => level_events::ANIMATION_VAULT_ACTIVATE,
        "ANIMATION_VAULT_DEACTIVATE" => level_events::ANIMATION_VAULT_DEACTIVATE,
        "ANIMATION_VAULT_EJECT_ITEM" => level_events::ANIMATION_VAULT_EJECT_ITEM,
        // Trial spawner events
        "PARTICLE_TRIAL_SPAWNER_DETECTION" => level_events::PARTICLE_TRIAL_SPAWNER_DETECTION,
        "PARTICLE_TRIAL_SPAWNER_DETECTION_CHARGED" => level_events::PARTICLE_TRIAL_SPAWNER_DETECTION_CHARGED,
        "PARTICLE_TRIAL_SPAWNER_BECOME_CHARGED" => level_events::PARTICLE_TRIAL_SPAWNER_BECOME_CHARGED,
        "PARTICLE_TRIAL_SPAWNER_SPAWNING" => level_events::PARTICLE_TRIAL_SPAWNER_SPAWNING,
        "PARTICLE_TRIAL_SPAWNER_EJECTING" => level_events::PARTICLE_TRIAL_SPAWNER_EJECTING,
        // Sound events
        "SOUND_DOOR_OPEN" | "DOOR_OPEN" => level_events::SOUND_DOOR_OPEN,
        "SOUND_CLICK" | "CLICK" => level_events::SOUND_CLICK,
        "SOUND_CLICK_FAIL" => level_events::SOUND_CLICK_FAIL,
        "SOUND_LAUNCH" | "LAUNCH" => level_events::SOUND_LAUNCH,
        "SOUND_FIZZ" | "FIZZ" => level_events::SOUND_FIZZ,
        "SOUND_FUSE" | "FUSE" => level_events::SOUND_FUSE,
        "SOUND_ANVIL_USED" | "ANVIL_USE" => level_events::SOUND_ANVIL_USED,
        "SOUND_ANVIL_LAND" | "ANVIL_LAND" => level_events::SOUND_ANVIL_LAND,
        "SOUND_ANVIL_BROKEN" | "ANVIL_BREAK" => level_events::SOUND_ANVIL_BROKEN,
        "SOUND_BLAZE_FIREBALL" | "BLAZE_FIREBALL" => level_events::SOUND_BLAZE_FIREBALL,
        "SOUND_GHAST_FIREBALL" | "GHAST_FIREBALL" => level_events::SOUND_GHAST_FIREBALL,
        "SOUND_GHAST_WARNING" | "GHAST_WARN" => level_events::SOUND_GHAST_WARNING,
        "SOUND_ENDERMAN_TELEPORT" | "ENDERMAN_TELEPORT" => level_events::SOUND_ENDERMAN_TELEPORT,
        "SOUND_TOTEM_USED" | "TOTEM" => level_events::SOUND_TOTEM_USED,
        _ => {
            // Unknown event - fall back to PlaySound
            tracing::debug!(
                "[LevelEvent] Unknown event '{}' at {:?}, falling back to PlaySound",
                event_name,
                position
            );
            send_play_sound_packet(session, event_name, position, 1.0, 1.0);
            return;
        }
    };

    let pos = Vector3f::new(position.x, position.y, position.z);
    let packet = LevelEventPacket {
        event_type: event_id,
        position: pos,
        data: 0,
    };

    session.send_packet(&packet);
    tracing::trace!("[LevelEvent] Sent event {} at {:?}", event_name, position);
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
    use bedrock_protocol_rs::packet::{LevelSoundEventPacket, sound_events};
    use bedrock_protocol_rs::types::Vector3f;

    // Special handling for note block sounds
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
