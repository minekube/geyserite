//! Java level event translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaLevelEventTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaLevelEventTranslator.java
//!
//! This translator handles world-level events like particles, sounds, and effects.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Level event type from Java
#[derive(Debug, Clone)]
pub enum LevelEvent {
    /// Play jukebox song
    SoundPlayJukeboxSong { record_id: i32 },
    /// Stop jukebox song
    SoundStopJukeboxSong,
    /// Break block particles
    ParticlesDestroyBlock { block_state: i32 },
    /// Smoke particles (dispenser shooting)
    ParticlesShootSmoke { direction: i32 },
    /// White smoke particles
    ParticlesShootWhiteSmoke { direction: i32 },
    /// Potion splash
    ParticlesPotionSplash { potion_id: i32 },
    /// Eye of ender shattering
    ParticlesEyeOfEnderDeath,
    /// Mob spawner particles
    ParticlesMobblockSpawn,
    /// Bone meal particles
    ParticlesPlantGrowth { particle_count: i32 },
    /// Dragon fireball splash
    ParticlesDragonFireballSplash { has_sound: bool },
    /// Dragon destroying blocks
    ParticlesDragonBlockBreak,
    /// Water evaporating
    ParticlesWaterEvaporating,
    /// End gateway spawning
    AnimationEndGatewaySpawn,
    /// Electric spark
    ParticlesElectricSpark,
    /// Composter fill
    ComposterFill { success: bool },
    /// Lava fizz
    LavaFizz,
    /// Redstone torch burnout
    RedstoneTorchBurnout,
    /// End portal frame fill
    EndPortalFrameFill,
    /// Dripstone drip
    DripstoneDrip,
    /// Wax on particles
    ParticlesWaxOn,
    /// Wax off particles
    ParticlesWaxOff,
    /// Scrape particles
    ParticlesScrape,
    /// Sculk charge
    ParticlesSculkCharge { charge: i32 },
    /// Sculk shriek
    ParticlesSculkShriek,
    /// Brush complete
    ParticlesBrushComplete,
    /// Egg crack
    ParticlesEggCrack,
    /// Spawn cobweb animation
    AnimationSpawnCobweb,
    /// Vault activate
    AnimationVaultActivate,
    /// Vault deactivate
    AnimationVaultDeactivate,
    /// Vault eject item
    AnimationVaultEjectItem,
    /// Unknown event
    Unknown { event_id: i32, data: i32 },
}

/// Java level event packet
#[derive(Debug, Clone)]
pub struct ClientboundLevelEventPacket {
    /// Event type
    pub event: LevelEvent,
    /// Position X
    pub x: i32,
    /// Position Y
    pub y: i32,
    /// Position Z
    pub z: i32,
    /// Whether to broadcast globally
    pub broadcast: bool,
}

/// Bedrock level event constants
mod bedrock_events {
    pub const PARTICLE_DESTROY_BLOCK: i32 = 2001;
    pub const PARTICLE_EVAPORATE: i32 = 2005;
    pub const PARTICLE_POTION_SPLASH: i32 = 2002;
    pub const PARTICLE_EYE_OF_ENDER_DEATH: i32 = 2003;
    pub const PARTICLE_MOB_BLOCK_SPAWN: i32 = 2004;
    pub const PARTICLE_CROP_GROWTH: i32 = 2005;
    pub const PARTICLE_SHOOT: i32 = 2000;
    pub const PARTICLE_EXPLOSION: i32 = 2008;
    pub const PARTICLE_EVAPORATE_WATER: i32 = 2027;
    pub const PARTICLE_ELECTRIC_SPARK: i32 = 3610;
    pub const PARTICLE_WAX_ON: i32 = 9800;
    pub const PARTICLE_WAX_OFF: i32 = 9801;
    pub const PARTICLE_SCRAPE: i32 = 9802;
    pub const PARTICLE_DRIPSTONE_DRIP: i32 = 9806;
}

/// Translator for Java level event packets
pub struct JavaLevelEventTranslator;

impl PacketTranslator<ClientboundLevelEventPacket> for JavaLevelEventTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundLevelEventPacket) {
        use bedrockrs_proto::v786::packets::LevelEventPacket;
        use bedrockrs_proto::v786::GamePackets;

        let pos = vek::Vec3::new(
            packet.x as f32 + 0.5,
            packet.y as f32 + 0.5,
            packet.z as f32 + 0.5,
        );

        let (event_id, event_data, adjusted_pos) = match &packet.event {
            LevelEvent::ParticlesDestroyBlock { block_state } => {
                // Map Java block state to Bedrock block ID for break particles
                let bedrock_id = java_to_bedrock_block(*block_state);
                (bedrock_events::PARTICLE_DESTROY_BLOCK, bedrock_id as i32, pos)
            }
            LevelEvent::ParticlesShootSmoke { direction } | LevelEvent::ParticlesShootWhiteSmoke { direction } => {
                let (data, pos_adj) = smoke_direction_to_bedrock(*direction, pos);
                let event = if matches!(packet.event, LevelEvent::ParticlesShootSmoke { .. }) {
                    bedrock_events::PARTICLE_SHOOT
                } else {
                    bedrock_events::PARTICLE_SHOOT // White smoke uses same ID with different data
                };
                (event, data, pos_adj)
            }
            LevelEvent::ParticlesPotionSplash { potion_id } => {
                let adjusted = vek::Vec3::new(pos.x, pos.y - 0.5, pos.z);
                (bedrock_events::PARTICLE_POTION_SPLASH, *potion_id, adjusted)
            }
            LevelEvent::ParticlesEyeOfEnderDeath => {
                (bedrock_events::PARTICLE_EYE_OF_ENDER_DEATH, 0, pos)
            }
            LevelEvent::ParticlesMobblockSpawn => {
                (bedrock_events::PARTICLE_MOB_BLOCK_SPAWN, 0, pos)
            }
            LevelEvent::ParticlesPlantGrowth { particle_count } => {
                (bedrock_events::PARTICLE_CROP_GROWTH, *particle_count, pos)
            }
            LevelEvent::ParticlesWaterEvaporating => {
                let adjusted = vek::Vec3::new(pos.x - 0.5, pos.y + 0.5, pos.z - 0.5);
                (bedrock_events::PARTICLE_EVAPORATE_WATER, 0, adjusted)
            }
            LevelEvent::AnimationEndGatewaySpawn => {
                // Also play explosion sound
                (bedrock_events::PARTICLE_EXPLOSION, 0, pos)
            }
            LevelEvent::ParticlesElectricSpark => {
                (bedrock_events::PARTICLE_ELECTRIC_SPARK, 0, pos)
            }
            LevelEvent::ComposterFill { success: _ } => {
                (bedrock_events::PARTICLE_CROP_GROWTH, 0, pos)
            }
            LevelEvent::LavaFizz | LevelEvent::RedstoneTorchBurnout => {
                let adjusted = vek::Vec3::new(pos.x - 0.5, pos.y + 0.7, pos.z - 0.5);
                (bedrock_events::PARTICLE_EVAPORATE, 0, adjusted)
            }
            LevelEvent::EndPortalFrameFill => {
                let adjusted = vek::Vec3::new(pos.x - 0.5, pos.y + 0.3125, pos.z - 0.5);
                (bedrock_events::PARTICLE_EVAPORATE, 0, adjusted)
            }
            LevelEvent::DripstoneDrip => {
                (bedrock_events::PARTICLE_DRIPSTONE_DRIP, 0, pos)
            }
            LevelEvent::ParticlesWaxOn => {
                (bedrock_events::PARTICLE_WAX_ON, 0, pos)
            }
            LevelEvent::ParticlesWaxOff => {
                (bedrock_events::PARTICLE_WAX_OFF, 0, pos)
            }
            LevelEvent::ParticlesScrape => {
                (bedrock_events::PARTICLE_SCRAPE, 0, pos)
            }
            LevelEvent::ParticlesEggCrack => {
                // Villager happy particles
                (2005, 0, pos)
            }
            LevelEvent::SoundPlayJukeboxSong { record_id } => {
                // Play jukebox song - send sound and display "Now playing" text
                play_jukebox_song(session, *record_id, packet.x, packet.y, packet.z, packet.broadcast);
                return;
            }
            LevelEvent::SoundStopJukeboxSong => {
                // Stop the jukebox sound
                stop_jukebox_song(session, packet.x, packet.y, packet.z);
                return;
            }
            LevelEvent::ParticlesSculkCharge { charge: _ } |
            LevelEvent::ParticlesSculkShriek |
            LevelEvent::ParticlesBrushComplete |
            LevelEvent::ParticlesDragonFireballSplash { .. } |
            LevelEvent::ParticlesDragonBlockBreak |
            LevelEvent::AnimationSpawnCobweb |
            LevelEvent::AnimationVaultActivate |
            LevelEvent::AnimationVaultDeactivate |
            LevelEvent::AnimationVaultEjectItem => {
                // TODO: Implement these complex events
                tracing::trace!("Unhandled level event: {:?}", packet.event);
                return;
            }
            LevelEvent::Unknown { event_id, data } => {
                tracing::debug!("Unknown level event {} with data {}", event_id, data);
                return;
            }
        };

        let level_event = LevelEventPacket {
            event_id,
            position: adjusted_pos,
            data: event_data,
        };

        session.queue_upstream_packet(GamePackets::LevelEvent(level_event));
    }
}

/// Convert Java block state ID to Bedrock block runtime ID
///
/// Uses the block mappings from BlockRegistries when available.
fn java_to_bedrock_block(java_state: i32) -> u32 {
    use crate::registry::BlockRegistries;

    // Air is typically 0 in both systems
    if java_state == 0 {
        return 0;
    }

    // Try to get proper mapping from block registries
    if let Some(mappings) = BlockRegistries::get_default_mappings() {
        return mappings.get_bedrock_block_id(java_state) as u32;
    }

    // Fallback: just use the java state as bedrock (incorrect but allows basic testing)
    tracing::trace!(
        "Block registry not loaded, using fallback mapping for Java state {}",
        java_state
    );
    java_state as u32
}

/// Convert Java smoke direction to Bedrock format
fn smoke_direction_to_bedrock(direction: i32, pos: vek::Vec3<f32>) -> (i32, vek::Vec3<f32>) {
    match direction {
        0 => (4, vek::Vec3::new(pos.x, pos.y - 0.9, pos.z)),        // Down
        1 => (4, vek::Vec3::new(pos.x, pos.y + 0.5, pos.z)),        // Up
        2 => (1, vek::Vec3::new(pos.x, pos.y - 0.2, pos.z - 0.7)),  // North
        3 => (7, vek::Vec3::new(pos.x, pos.y - 0.2, pos.z + 0.7)),  // South
        4 => (3, vek::Vec3::new(pos.x - 0.7, pos.y - 0.2, pos.z)),  // West
        5 => (5, vek::Vec3::new(pos.x + 0.7, pos.y - 0.2, pos.z)),  // East
        _ => (4, pos),
    }
}

impl JavaLevelEventTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaLevelEventTranslator {
    fn default() -> Self {
        Self::new()
    }
}

/// Play jukebox song at a position
///
/// Sends a PlaySoundPacket and a "Now Playing" text popup to the client.
fn play_jukebox_song(
    session: &GeyserSession,
    record_id: i32,
    x: i32,
    y: i32,
    z: i32,
    broadcast: bool,
) {
    use bedrockrs_proto::v786::packets::{PlaySoundPacket, TextPacket};
    use bedrockrs_proto::v786::types::NetworkBlockPosition;
    use bedrockrs_proto::v786::enums::TextPacketType;
    use bedrockrs_proto::v786::GamePackets;

    let pos_x = x as f32 + 0.5;
    let pos_y = y as f32 + 0.5;
    let pos_z = z as f32 + 0.5;

    // TODO: Look up the actual sound name from the jukebox song registry
    // For now, use a basic record sound mapping based on record ID
    // Bedrock uses record.* sound names for music discs
    let sound_name = match record_id {
        0 => "record.13",
        1 => "record.cat",
        2 => "record.blocks",
        3 => "record.chirp",
        4 => "record.far",
        5 => "record.mall",
        6 => "record.mellohi",
        7 => "record.stal",
        8 => "record.strad",
        9 => "record.ward",
        10 => "record.11",
        11 => "record.wait",
        12 => "record.otherside",
        13 => "record.5",
        14 => "record.pigstep",
        15 => "record.relic",
        16 => "record.creator",
        17 => "record.creator_music_box",
        18 => "record.precipice",
        _ => {
            tracing::debug!("Unknown record ID: {}", record_id);
            "record.cat"
        }
    };

    // Store the active record in the world cache so we can stop it later
    session.world_cache().add_active_record(x, y, z, sound_name.to_string());

    // Send the sound
    // Bedrock uses fixed-point position (multiply by 8)
    let sound_packet = PlaySoundPacket {
        name: sound_name.to_string(),
        position: NetworkBlockPosition {
            x: (pos_x * 8.0) as i32,
            y: (pos_y * 8.0) as u32,
            z: (pos_z * 8.0) as i32,
        },
        volume: 4.0, // Jukeboxes have large volume range
        pitch: 1.0,
    };

    session.queue_upstream_packet(GamePackets::PlaySound(sound_packet));

    // Show "Now Playing" text popup
    // Bedrock uses JUKEBOX_POPUP type for this
    let _song_name = match record_id {
        0 => "C418 - 13",
        1 => "C418 - cat",
        2 => "C418 - blocks",
        3 => "C418 - chirp",
        4 => "C418 - far",
        5 => "C418 - mall",
        6 => "C418 - mellohi",
        7 => "C418 - stal",
        8 => "C418 - strad",
        9 => "C418 - ward",
        10 => "C418 - 11",
        11 => "C418 - wait",
        12 => "Lena Raine - otherside",
        13 => "Samuel Åberg - 5",
        14 => "Lena Raine - Pigstep",
        15 => "Aaron Cherof - Relic",
        16 => "Lena Raine - Creator",
        17 => "Lena Raine - Creator (Music Box)",
        18 => "Aaron Cherof - Precipice",
        _ => "Unknown Record",
    };

    // Send "Now Playing" text packet
    // JukeboxPopup variant contains the message and parameters directly
    let text_packet = TextPacket {
        message_type: TextPacketType::JukeboxPopup {
            message: "record.nowPlaying".to_string(),
            parameter_list: vec![_song_name.to_string()],
        },
        localize: true,
        sender_xuid: String::new(),
        platform_id: String::new(),
        filtered_message: String::new(),
    };

    session.queue_upstream_packet(GamePackets::Text(text_packet));

    tracing::debug!(
        "Playing jukebox song {} at ({}, {}, {}), broadcast={}",
        sound_name, x, y, z, broadcast
    );
}

/// Stop jukebox song at a position
fn stop_jukebox_song(session: &GeyserSession, x: i32, y: i32, z: i32) {
    use bedrockrs_proto::v786::packets::StopSoundPacket;
    use bedrockrs_proto::v786::GamePackets;

    // Get and remove the active record
    if let Some(sound_name) = session.world_cache().remove_active_record(x, y, z) {
        let stop_packet = StopSoundPacket {
            sound_name: sound_name.clone(),
            stop_all_sounds: false,
            stop_music_legacy: false,
        };

        session.queue_upstream_packet(GamePackets::StopSound(stop_packet));
        tracing::debug!("Stopped jukebox sound '{}' at ({}, {}, {})", sound_name, x, y, z);
    } else {
        // If we don't have a tracked record, try stopping all record sounds
        tracing::debug!("No active record found at ({}, {}, {}), attempting generic stop", x, y, z);

        // Stop all common record sounds
        for sound in &["record.13", "record.cat", "record.blocks", "record.chirp",
                       "record.far", "record.mall", "record.mellohi", "record.stal",
                       "record.strad", "record.ward", "record.11", "record.wait",
                       "record.otherside", "record.5", "record.pigstep", "record.relic",
                       "record.creator", "record.creator_music_box", "record.precipice"] {
            let stop_packet = StopSoundPacket {
                sound_name: sound.to_string(),
                stop_all_sounds: false,
                stop_music_legacy: false,
            };
            session.queue_upstream_packet(GamePackets::StopSound(stop_packet));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_smoke_direction() {
        let pos = vek::Vec3::new(0.0, 0.0, 0.0);
        let (data, _) = smoke_direction_to_bedrock(0, pos); // Down
        assert_eq!(data, 4);
    }

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundLevelEventPacket {
            event: LevelEvent::ParticlesDestroyBlock { block_state: 1 },
            x: 100,
            y: 64,
            z: 200,
            broadcast: false,
        };

        assert_eq!(packet.x, 100);
        if let LevelEvent::ParticlesDestroyBlock { block_state } = packet.event {
            assert_eq!(block_state, 1);
        }
    }
}
