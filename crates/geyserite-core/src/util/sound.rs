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
    tracing::debug!(
        "[PlaySound] No mapping for {}, using original",
        java_identifier
    );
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
            tracing::debug!(
                "[Builtin] Sound mapping for {} not found; assuming custom.",
                sound_identifier
            );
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
                send_level_event_packet(
                    session,
                    &mapping.bedrock.clone().unwrap_or_default(),
                    position,
                );
                return;
            }

            // Try to send as LevelSoundEvent
            let bedrock_sound = mapping.bedrock.as_deref().unwrap_or(sound_identifier);
            let sound_event =
                to_sound_event(bedrock_sound).or_else(|| to_sound_event(sound_identifier));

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
    use bedrock_protocol_rs::packet::PlaySoundPacket;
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
        server_sound_handle: None,
    };

    session.send_packet(&packet);
}

/// Send a LevelEventPacket for a sound (used for some special sounds)
///
/// Maps the event name to a Bedrock level event ID and sends the packet.
fn send_level_event_packet(session: &GeyserSession, event_name: &str, position: vek::Vec3<f32>) {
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
        "PARTICLE_TRIAL_SPAWNER_DETECTION_CHARGED" => {
            level_events::PARTICLE_TRIAL_SPAWNER_DETECTION_CHARGED
        }
        "PARTICLE_TRIAL_SPAWNER_BECOME_CHARGED" => {
            level_events::PARTICLE_TRIAL_SPAWNER_BECOME_CHARGED
        }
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

/// Java block state ID for air.
///
/// Matches `Block.JAVA_AIR_ID` (`org/geysermc/geyser/level/block/type/Block.java`), used below
/// as the fallback when a `PLACE` sound mapping's `identifier` doesn't resolve to a known Java
/// block state identifier.
const JAVA_AIR_ID: i32 = 0;

/// Send a LevelSoundEventPacket to the Bedrock client
///
/// `identifier` here is `SoundMapping.identifier()` - see [`SoundMapping`](crate::registry::SoundMapping)
/// - which for a `PLACE` sound mapping holds a *Java block state identifier* (e.g.
/// `"minecraft:grass_block"`), not the Bedrock entity/block "identifier" field the
/// `LevelSoundEventPacket` itself carries.
fn send_level_sound_event_packet(
    session: &GeyserSession,
    event: u32,
    position: vek::Vec3<f32>,
    identifier: &str,
    mut extra_data: i32,
    pitch: f32,
) {
    use bedrock_protocol_rs::packet::{sound_events, LevelSoundEventPacket};
    use bedrock_protocol_rs::types::Vector3f;

    // The packet's own "identifier" field (distinct from the `identifier` parameter above once
    // the PLACE branch below fires) - defaults to passthrough, overridden to ":" for PLACE.
    let mut packet_identifier = identifier.to_string();

    // Special handling for note block sounds
    if event == sound_events::NOTE {
        // Minecraft Wiki: 2^(x/12) = Java pitch where x is -12 to 12
        // Convert Java pitch to Bedrock note value
        let note_offset = ((pitch.log2() * 12.0).round() as i32) + 12;
        extra_data += note_offset;
    } else if event == sound_events::PLACE && extra_data == -1 {
        // Ported from `SoundUtils.playSound()`'s `sound == SoundEvent.PLACE && soundMapping.extraData() == -1`
        // branch: PLACE sound mappings that omit `extra_data` in sounds.json (defaulted to -1 by
        // `SoundRegistries::load()` - see that function's doc comment) need their extra data (the
        // Bedrock block runtime ID) resolved at runtime from the mapping's `identifier` field,
        // which for these entries holds a Java block state identifier rather than the usual
        // Bedrock entity-sound "identifier".
        use crate::registry::BlockRegistries;

        match resolve_place_extra_data(
            identifier,
            |id| {
                BlockRegistries::java_block_state_identifier_to_id()
                    .get()
                    .and_then(|map| map.get(id).copied())
            },
            |java_id| {
                session
                    .block_mappings()
                    .map(|mappings| mappings.get_bedrock_block_id(java_id))
                    .unwrap_or(0)
            },
        ) {
            Some(resolved) => extra_data = resolved,
            None => tracing::debug!(
                "PLACE sound mapping identifier was invalid! Please report: identifier={}, event={}",
                identifier,
                event
            ),
        }
        packet_identifier = ":".to_string();
    }

    let pos = Vector3f::new(position.x, position.y, position.z);
    let mut packet = LevelSoundEventPacket::new(event, pos)
        .with_extra_data(extra_data)
        .with_identifier(&packet_identifier);

    // Set baby mob and global flags
    packet.baby_sound = false;
    packet.relative_volume_disabled = false;

    session.send_packet(&packet);
}

/// Pure decision logic for the `PLACE` sound extra-data branch in [`send_level_sound_event_packet`],
/// split out so it's testable without a full `GeyserSession`. Mirrors `SoundUtils.playSound()`'s:
/// ```java
/// if (!soundMapping.identifier().equals(":")) {
///     int javaId = BlockRegistries.JAVA_BLOCK_STATE_IDENTIFIER_TO_ID.get().getOrDefault(soundMapping.identifier(), Block.JAVA_AIR_ID);
///     soundPacket.setExtraData(session.getBlockMappings().getBedrockBlockId(javaId));
/// } else {
///     session.getGeyser().getLogger().debug("PLACE sound mapping identifier was invalid! Please report: " + soundMapping);
/// }
/// ```
/// Returns `Some(extra_data)` (the resolved Bedrock block runtime ID) on the normal path, or
/// `None` when `identifier` is literally `":"` - matching Java's invalid-mapping debug-log branch,
/// which leaves `extraData` untouched (callers should keep whatever value they already had).
fn resolve_place_extra_data(
    identifier: &str,
    java_id_for_identifier: impl FnOnce(&str) -> Option<i32>,
    bedrock_block_id_for_java_id: impl FnOnce(i32) -> i32,
) -> Option<i32> {
    if identifier == ":" {
        return None;
    }
    let java_id = java_id_for_identifier(identifier).unwrap_or(JAVA_AIR_ID);
    Some(bedrock_block_id_for_java_id(java_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_place_extra_data_invalid_identifier_returns_none() {
        let result = resolve_place_extra_data(":", |_| None, |_| panic!("should not be called"));
        assert_eq!(result, None);
    }

    #[test]
    fn resolve_place_extra_data_known_identifier_resolves_bedrock_block_id() {
        let result = resolve_place_extra_data(
            "minecraft:grass_block",
            |id| {
                assert_eq!(id, "minecraft:grass_block");
                Some(42)
            },
            |java_id| {
                assert_eq!(java_id, 42);
                7777
            },
        );
        assert_eq!(result, Some(7777));
    }

    #[test]
    fn resolve_place_extra_data_unknown_identifier_falls_back_to_java_air_id() {
        // Matches Java's `.getOrDefault(soundMapping.identifier(), Block.JAVA_AIR_ID)` - an
        // identifier with no entry in JAVA_BLOCK_STATE_IDENTIFIER_TO_ID resolves via air (id 0),
        // not a lookup failure.
        let result = resolve_place_extra_data(
            "minecraft:some_untracked_block",
            |_| None,
            |java_id| {
                assert_eq!(java_id, JAVA_AIR_ID);
                999
            },
        );
        assert_eq!(result, Some(999));
    }
}
