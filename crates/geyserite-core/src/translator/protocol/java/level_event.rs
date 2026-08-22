//! Java level event translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaLevelEventTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaLevelEventTranslator.java
//!
//! This translator handles world-level events like particles, sounds, and effects.

use bedrock_protocol_rs::packet::{
        level_events, LevelEventGenericPacket, LevelEventPacket, LevelSoundEventPacket, PlaySoundPacket,
    StopSoundPacket, TextPacket, TextType, sound_events,
};
    use bedrock_protocol_rs::types::Vector3f;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::ClientboundLevelEventPacket;

/// Level event type from Java (parsed from event_id and data)
#[derive(Debug, Clone)]
pub enum LevelEvent {
    /// Sound bat liftoff (Java event 1025) - sends TAKEOFF sound event
    /// Ported from: effects.json SOUND_BAT_LIFTOFF → soundEvent TAKEOFF, identifier minecraft:bat
    SoundBatLiftoff,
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
    /// Sculk charge (requires LevelEventGenericPacket)
    /// facing is a bitmask of Direction flags (Down=1, Up=2, North=4, South=8, West=16, East=32)
    ParticlesSculkCharge { charge: i32, facing: i16 },
    /// Sculk shriek (requires LevelEventGenericPacket)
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
    /// Trial spawner detect player
    ParticlesTrialSpawnerDetectPlayer { detected_players: i32 },
    /// Trial spawner detect player (ominous)
    ParticlesTrialSpawnerDetectPlayerOminous { detected_players: i32 },
    /// Trial spawner become ominous
    ParticlesTrialSpawnerBecomeOminous,
    /// Trial spawner spawn mob at position
    ParticlesTrialSpawnerSpawnMobAt { is_ominous: bool },
    /// Trial spawner spawn
    ParticlesTrialSpawnerSpawn { is_ominous: bool },
    /// Trial spawner spawn item
    ParticlesTrialSpawnerSpawnItem,
    /// Trial spawner eject item animation
    AnimationTrialSpawnerEjectItem,
    /// Unknown event
    Unknown { event_id: i32, data: i32 },
}

impl LevelEvent {
    /// Parse a LevelEvent from event ID and data
    pub fn from_id_and_data(event_id: i32, data: i32) -> Self {
        match event_id {
            // Sound events handled via effects.json registry (soundEvent type)
            // These send LevelSoundEventPacket rather than LevelEventPacket
            1025 => Self::SoundBatLiftoff,
            1010 => Self::SoundPlayJukeboxSong { record_id: data },
            1011 => Self::SoundStopJukeboxSong,
            2001 => Self::ParticlesDestroyBlock { block_state: data },
            2000 => Self::ParticlesShootSmoke { direction: data },
            2010 => Self::ParticlesShootWhiteSmoke { direction: data },
            2002 => Self::ParticlesPotionSplash { potion_id: data },
            2007 => Self::ParticlesPotionSplash { potion_id: data }, // Instant potion splash
            2003 => Self::ParticlesEyeOfEnderDeath,
            2004 => Self::ParticlesMobblockSpawn,
            1505 => Self::ParticlesPlantGrowth { particle_count: data },
            2006 => Self::ParticlesDragonFireballSplash { has_sound: data == 1 },
            2008 => Self::ParticlesDragonBlockBreak,
            2009 => Self::ParticlesWaterEvaporating,
            3000 => Self::AnimationEndGatewaySpawn,
            3002 => Self::ParticlesElectricSpark,
            1500 => Self::ComposterFill { success: data > 0 },
            1501 => Self::LavaFizz,
            1502 => Self::RedstoneTorchBurnout,
            1503 => Self::EndPortalFrameFill,
            1504 => Self::DripstoneDrip,
            3003 => Self::ParticlesWaxOn,
            3004 => Self::ParticlesWaxOff,
            3005 => Self::ParticlesScrape,
            3006 => Self::ParticlesSculkCharge { charge: data, facing: 0 }, // facing not used in raw form
            3007 => Self::ParticlesSculkShriek,
            3008 => Self::ParticlesBrushComplete,
            3009 => Self::ParticlesEggCrack,
            3018 => Self::AnimationSpawnCobweb,
            3015 => Self::AnimationVaultActivate,
            3016 => Self::AnimationVaultDeactivate,
            3017 => Self::AnimationVaultEjectItem,
            3013 => Self::ParticlesTrialSpawnerDetectPlayer { detected_players: data },
            3019 => Self::ParticlesTrialSpawnerDetectPlayerOminous { detected_players: data },
            3020 => Self::ParticlesTrialSpawnerBecomeOminous,
            3012 => Self::ParticlesTrialSpawnerSpawnMobAt { is_ominous: data == 1 },
            3011 => Self::ParticlesTrialSpawnerSpawn { is_ominous: data == 1 },
            3021 => Self::ParticlesTrialSpawnerSpawnItem,
            3014 => Self::AnimationTrialSpawnerEjectItem,
            _ => Self::Unknown { event_id, data },
        }
    }
}



/// Translator for Java level event packets
pub struct JavaLevelEventTranslator;

impl PacketTranslator<ClientboundLevelEventPacket> for JavaLevelEventTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundLevelEventPacket) {
        let pos = Vector3f::new(
            packet.x as f32 + 0.5,
            packet.y as f32 + 0.5,
            packet.z as f32 + 0.5,
        );

        // Parse the event from the raw event_id and data
        let event = LevelEvent::from_id_and_data(packet.event_id, packet.data);

        let (event_id, event_data, adjusted_pos) = match &event {
            LevelEvent::SoundBatLiftoff => {
                // Ported from: effects.json SOUND_BAT_LIFTOFF → soundEvent TAKEOFF, identifier minecraft:bat
                let sound_packet = LevelSoundEventPacket {
                    sound: sound_events::TAKEOFF,
                    position: pos,
                    extra_data: -1,
                    identifier: "minecraft:bat".to_string(),
                    baby_sound: false,
                    relative_volume_disabled: false,
                    entity_unique_id: 0,
                    fire_at_position: None,
                };
                session.send_packet(&sound_packet);
                return;
            }
            LevelEvent::ParticlesDestroyBlock { block_state } => {
                // Map Java block state to Bedrock block ID for break particles
                let bedrock_id = java_to_bedrock_block(*block_state);
                (level_events::PARTICLE_DESTROY_BLOCK, bedrock_id as i32, pos)
            }
            LevelEvent::ParticlesShootSmoke { direction } | LevelEvent::ParticlesShootWhiteSmoke { direction } => {
                let (data, pos_adj) = smoke_direction_to_bedrock(*direction, pos);
                // White smoke uses same ID with different data
                (level_events::PARTICLE_SHOOT, data, pos_adj)
            }
            LevelEvent::ParticlesPotionSplash { potion_id } => {
                let adjusted = Vector3f::new(pos.x, pos.y - 0.5, pos.z);
                // Play glass breaking sound
                play_sound_event(session, sound_events::GLASS, pos);
                (level_events::PARTICLE_POTION_SPLASH, *potion_id, adjusted)
            }
            LevelEvent::ParticlesEyeOfEnderDeath => {
                (level_events::PARTICLE_EYE_OF_ENDER_DEATH, 0, pos)
            }
            LevelEvent::ParticlesMobblockSpawn => {
                (level_events::PARTICLE_MOB_BLOCK_SPAWN, 0, pos)
            }
            LevelEvent::ParticlesPlantGrowth { particle_count } => {
                (level_events::PARTICLE_CROP_GROWTH, *particle_count, pos)
            }
            LevelEvent::ParticlesWaterEvaporating => {
                let adjusted = Vector3f::new(pos.x - 0.5, pos.y + 0.5, pos.z - 0.5);
                (level_events::PARTICLE_EVAPORATE_WATER, 0, adjusted)
            }
            LevelEvent::AnimationEndGatewaySpawn => {
                // Play explosion sound
                play_sound_event(session, sound_events::EXPLODE, pos);
                (level_events::PARTICLE_EXPLOSION, 0, pos)
            }
            LevelEvent::ParticlesElectricSpark => {
                (level_events::PARTICLE_ELECTRIC_SPARK, 0, pos)
            }
            LevelEvent::ComposterFill { success } => {
                // Play composter fill sound
                if *success {
                    play_sound_event(session, sound_events::BLOCK_COMPOSTER_FILL_LAYER, pos);
                } else {
                    play_sound_event(session, sound_events::BLOCK_COMPOSTER_FILL, pos);
                }
                (level_events::PARTICLE_CROP_GROWTH, 0, pos)
            }
            LevelEvent::LavaFizz | LevelEvent::RedstoneTorchBurnout => {
                let adjusted = Vector3f::new(pos.x - 0.5, pos.y + 0.7, pos.z - 0.5);
                // Play extinguish fire sound
                play_sound_event(session, sound_events::EXTINGUISH_FIRE, pos);
                (level_events::PARTICLE_EVAPORATE, 0, adjusted)
            }
            LevelEvent::EndPortalFrameFill => {
                let adjusted = Vector3f::new(pos.x - 0.5, pos.y + 0.3125, pos.z - 0.5);
                // Play end portal frame fill sound
                play_sound_event(session, sound_events::BLOCK_END_PORTAL_FRAME_FILL, pos);
                (level_events::PARTICLE_EVAPORATE, 0, adjusted)
            }
            LevelEvent::DripstoneDrip => {
                (level_events::PARTICLE_DRIPSTONE_DRIP, 0, pos)
            }
            LevelEvent::ParticlesWaxOn => {
                (level_events::PARTICLE_WAX_ON, 0, pos)
            }
            LevelEvent::ParticlesWaxOff => {
                (level_events::PARTICLE_WAX_OFF, 0, pos)
            }
            LevelEvent::ParticlesScrape => {
                (level_events::PARTICLE_SCRAPE, 0, pos)
            }
            LevelEvent::ParticlesEggCrack => {
                // Villager happy particles
                (level_events::PARTICLE_CROP_GROWTH, 0, pos)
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
            LevelEvent::ParticlesDragonBlockBreak => {
                (level_events::PARTICLE_DRAGON_DESTROY_BLOCK, 0, pos)
            }
            LevelEvent::AnimationSpawnCobweb => {
                (level_events::ANIMATION_SPAWN_COBWEB, 0, pos)
            }
            LevelEvent::AnimationVaultActivate => {
                (level_events::ANIMATION_VAULT_ACTIVATE, 0, pos)
            }
            LevelEvent::AnimationVaultDeactivate => {
                (level_events::ANIMATION_VAULT_DEACTIVATE, 0, pos)
            }
            LevelEvent::AnimationVaultEjectItem => {
                (level_events::ANIMATION_VAULT_EJECT_ITEM, 0, pos)
            }
            LevelEvent::AnimationTrialSpawnerEjectItem => {
                (level_events::PARTICLE_TRIAL_SPAWNER_EJECTING, 0, pos)
            }
            LevelEvent::ParticlesTrialSpawnerDetectPlayer { detected_players } => {
                // Position adjustment to match Java
                let adjusted = Vector3f::new(pos.x - 0.5, pos.y - 0.75, pos.z - 0.5);
                (level_events::PARTICLE_TRIAL_SPAWNER_DETECTION, *detected_players, adjusted)
            }
            LevelEvent::ParticlesTrialSpawnerDetectPlayerOminous { detected_players } => {
                // Ominous detection
                let adjusted = Vector3f::new(pos.x - 0.5, pos.y - 0.75, pos.z - 0.5);
                // Spawn ominous particles since Bedrock has a bug with this
                spawn_ominous_trial_spawner_particles(session, pos);
                (level_events::PARTICLE_TRIAL_SPAWNER_DETECTION_CHARGED, *detected_players, adjusted)
            }
            LevelEvent::ParticlesTrialSpawnerBecomeOminous => {
                let adjusted = Vector3f::new(pos.x - 0.5, pos.y - 0.5, pos.z - 0.5);
                // Spawn ominous particles since Bedrock has a bug with this
                spawn_ominous_trial_spawner_particles(session, pos);
                (level_events::PARTICLE_TRIAL_SPAWNER_BECOME_CHARGED, 0, adjusted)
            }
            LevelEvent::ParticlesTrialSpawnerSpawnMobAt { is_ominous } => {
                // 0 = orange flames, 1 = blue flames for ominous
                let data = if *is_ominous { 1 } else { 0 };
                (level_events::PARTICLE_TRIAL_SPAWNER_SPAWNING, data, pos)
            }
            LevelEvent::ParticlesTrialSpawnerSpawn { is_ominous } => {
                // Play spawn sound with random pitch
                let pitch = 0.8 + (rand::random::<f32>() * 0.3);
                play_sound_with_pitch(session, "trial_spawner.spawn_mob", pos, 1.0, pitch);
                let data = if *is_ominous { 1 } else { 0 };
                (level_events::PARTICLE_TRIAL_SPAWNER_SPAWNING, data, pos)
            }
            LevelEvent::ParticlesTrialSpawnerSpawnItem => {
                (level_events::PARTICLE_TRIAL_SPAWNER_EJECTING, 0, pos)
            }
            LevelEvent::ParticlesBrushComplete => {
                // Play brush completed sound event
                play_sound_event(session, sound_events::BRUSH_COMPLETED, pos);
                // Use particle effect - brush dust
                (level_events::PARTICLE_CROP_GROWTH, 0, pos) // Approximate with crop growth particles
            }
            LevelEvent::ParticlesDragonFireballSplash { has_sound } => {
                // Dragon fireball splash effect
                // Play explosion sound if has_sound is true
                if *has_sound {
                    play_sound_event(session, sound_events::EXPLODE, pos);
                }
                // Use eye of ender death effect as approximation
                (level_events::PARTICLE_EYE_OF_ENDER_DEATH, 0, pos)
            }
            LevelEvent::ParticlesSculkCharge { charge, facing } => {
                // Sculk charge events use LevelEventGenericPacket with NBT payload
                let (x, y, z) = (pos.x as i32, pos.y as i32, pos.z as i32);

                let (event_type, nbt_data) = if *charge > 0 {
                    // Sculk charge event - block gaining charge
                    let nbt = build_sculk_charge_nbt(x, y, z, *charge as i16, *facing);
                    (level_events::SCULK_CHARGE, nbt)
                } else {
                    // Sculk charge pop - block losing charge
                    let nbt = build_sculk_position_nbt(x, y, z);
                    (level_events::SCULK_CHARGE_POP, nbt)
                };

                let generic_packet = LevelEventGenericPacket::new(event_type).with_tag(nbt_data);
                session.send_packet(&generic_packet);
                return;
            }
            LevelEvent::ParticlesSculkShriek => {
                // Sculk shriek uses LevelEventGenericPacket with origin position
                let (x, y, z) = (pos.x as i32, pos.y as i32, pos.z as i32);
                let nbt_data = build_sculk_shriek_nbt(x, y, z);

                let generic_packet = LevelEventGenericPacket::new(level_events::PARTICLE_SCULK_SHRIEK)
                    .with_tag(nbt_data);
                session.send_packet(&generic_packet);

                // Also play the sculk shrieker sound
                play_sound_event(session, sound_events::SCULK_SHRIEKER_SHRIEK, pos);
                return;
            }
            LevelEvent::Unknown { event_id, data } => {
                tracing::debug!("Unknown level event {} with data {}", event_id, data);
                return;
            }
        };

        let level_event = LevelEventPacket {
            event_type: event_id,
            position: adjusted_pos,
            data: event_data,
        };

        session.send_packet(&level_event);
    }
}

/// Play a sound event at a position
fn play_sound_event(session: &GeyserSession, sound: u32, pos: Vector3f) {
    let sound_packet = LevelSoundEventPacket {
        sound,
        position: pos,
        extra_data: -1,
        identifier: String::new(),
        baby_sound: false,
        relative_volume_disabled: false,
        entity_unique_id: 0,
        fire_at_position: None,
    };
    session.send_packet(&sound_packet);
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
fn smoke_direction_to_bedrock(direction: i32, pos: Vector3f) -> (i32, Vector3f) {
    match direction {
        0 => (4, Vector3f::new(pos.x, pos.y - 0.9, pos.z)),        // Down
        1 => (4, Vector3f::new(pos.x, pos.y + 0.5, pos.z)),        // Up
        2 => (1, Vector3f::new(pos.x, pos.y - 0.2, pos.z - 0.7)),  // North
        3 => (7, Vector3f::new(pos.x, pos.y - 0.2, pos.z + 0.7)),  // South
        4 => (3, Vector3f::new(pos.x - 0.7, pos.y - 0.2, pos.z)),  // West
        5 => (5, Vector3f::new(pos.x + 0.7, pos.y - 0.2, pos.z)),  // East
        _ => (4, pos),
    }
}

/// Build NBT tag for sculk charge event
///
/// Creates a little-endian NBT compound with:
/// - x: Int (block X coordinate)
/// - y: Int (block Y coordinate)
/// - z: Int (block Z coordinate)
/// - charge: Short (charge amount)
/// - facing: Short (direction bitmask)
fn build_sculk_charge_nbt(x: i32, y: i32, z: i32, charge: i16, facing: i16) -> Vec<u8> {
    // Build NBT compound in little-endian Bedrock format
    // Format: Compound(empty name) { Int("x"), Int("y"), Int("z"), Short("charge"), Short("facing") } End
    let mut data = Vec::new();

    // Compound tag type (10) with empty name
    data.push(10); // TAG_Compound
    data.extend_from_slice(&0u16.to_le_bytes()); // name length = 0

    // Int "x"
    data.push(3); // TAG_Int
    data.extend_from_slice(&1u16.to_le_bytes()); // name length
    data.push(b'x');
    data.extend_from_slice(&x.to_le_bytes());

    // Int "y"
    data.push(3); // TAG_Int
    data.extend_from_slice(&1u16.to_le_bytes());
    data.push(b'y');
    data.extend_from_slice(&y.to_le_bytes());

    // Int "z"
    data.push(3); // TAG_Int
    data.extend_from_slice(&1u16.to_le_bytes());
    data.push(b'z');
    data.extend_from_slice(&z.to_le_bytes());

    // Short "charge"
    data.push(2); // TAG_Short
    data.extend_from_slice(&6u16.to_le_bytes()); // name length
    data.extend_from_slice(b"charge");
    data.extend_from_slice(&charge.to_le_bytes());

    // Short "facing"
    data.push(2); // TAG_Short
    data.extend_from_slice(&6u16.to_le_bytes()); // name length
    data.extend_from_slice(b"facing");
    data.extend_from_slice(&facing.to_le_bytes());

    // End tag
    data.push(0); // TAG_End

    data
}

/// Build NBT tag for sculk position (used by sculk charge pop)
///
/// Creates a little-endian NBT compound with just position:
/// - x: Int (block X coordinate)
/// - y: Int (block Y coordinate)
/// - z: Int (block Z coordinate)
fn build_sculk_position_nbt(x: i32, y: i32, z: i32) -> Vec<u8> {
    let mut data = Vec::new();

    // Compound tag type with empty name
    data.push(10); // TAG_Compound
    data.extend_from_slice(&0u16.to_le_bytes());

    // Int "x"
    data.push(3);
    data.extend_from_slice(&1u16.to_le_bytes());
    data.push(b'x');
    data.extend_from_slice(&x.to_le_bytes());

    // Int "y"
    data.push(3);
    data.extend_from_slice(&1u16.to_le_bytes());
    data.push(b'y');
    data.extend_from_slice(&y.to_le_bytes());

    // Int "z"
    data.push(3);
    data.extend_from_slice(&1u16.to_le_bytes());
    data.push(b'z');
    data.extend_from_slice(&z.to_le_bytes());

    // End tag
    data.push(0);

    data
}

/// Build NBT tag for sculk shriek event
///
/// Creates a little-endian NBT compound with origin position:
/// - originX: Int (origin X coordinate)
/// - originY: Int (origin Y coordinate)
/// - originZ: Int (origin Z coordinate)
fn build_sculk_shriek_nbt(x: i32, y: i32, z: i32) -> Vec<u8> {
    let mut data = Vec::new();

    // Compound tag type with empty name
    data.push(10); // TAG_Compound
    data.extend_from_slice(&0u16.to_le_bytes());

    // Int "originX"
    data.push(3);
    data.extend_from_slice(&7u16.to_le_bytes()); // "originX" length
    data.extend_from_slice(b"originX");
    data.extend_from_slice(&x.to_le_bytes());

    // Int "originY"
    data.push(3);
    data.extend_from_slice(&7u16.to_le_bytes());
    data.extend_from_slice(b"originY");
    data.extend_from_slice(&y.to_le_bytes());

    // Int "originZ"
    data.push(3);
    data.extend_from_slice(&7u16.to_le_bytes());
    data.extend_from_slice(b"originZ");
    data.extend_from_slice(&z.to_le_bytes());

    // End tag
    data.push(0);

    data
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
/// Uses the jukebox song registry to look up the sound event and description.
fn play_jukebox_song(
    session: &GeyserSession,
    record_id: i32,
    x: i32,
    y: i32,
    z: i32,
    _broadcast: bool,
) {
    let pos_x = x as f32 + 0.5;
    let pos_y = y as f32 + 0.5;
    let pos_z = z as f32 + 0.5;

    // Look up the jukebox song from the registry
    let registry_cache = session.registry_cache();
    let cache = registry_cache.read();
    let jukebox_song = cache.jukebox_song_by_id(record_id);

    let (sound_name, song_description) = if let Some(song) = jukebox_song {
        // Use registry data to get the sound and description
        // Convert sound event to Bedrock format (minecraft:music_disc.cat -> record.cat)
        let bedrock_sound = translate_jukebox_sound(&song.sound_event);
        let description = if song.description.is_empty() {
            // Fallback to sound event name if no description
            song.sound_event.clone()
        } else {
            song.description.clone()
        };
        (bedrock_sound, description)
    } else {
        // Fallback to hardcoded mappings for unknown registry IDs
        tracing::debug!("Unknown jukebox record_id: {}, using fallback", record_id);
        let (sound, desc) = fallback_jukebox_data(record_id);
        (sound.to_string(), desc.to_string())
    };

    // Drop the registry cache lock before sending packets
    drop(cache);

    // Store the active record in the world cache so we can stop it later
    session.world_cache().add_active_record(x, y, z, sound_name.clone());

    // Send the sound - new packet uses world coordinates directly
    let sound_packet = PlaySoundPacket {
        sound: sound_name.clone(),
        position: Vector3f::new(pos_x, pos_y, pos_z),
        volume: 4.0, // Jukeboxes have large volume range
        pitch: 1.0,
        loop_count: 0,
        server_sound_handle: None,
    };

    session.send_packet(&sound_packet);

    // Send "Now Playing" text packet
    let text_packet = TextPacket {
        text_type: TextType::JukeboxPopup,
        needs_translation: true,
        source_name: String::new(),
        message: "record.nowPlaying".to_string(),
        parameters: vec![song_description.clone()],
        xuid: String::new(),
        platform_chat_id: String::new(),
        filtered_message: String::new(),
    };

    session.send_packet(&text_packet);

    tracing::debug!(
        "Playing jukebox song '{}' ({}) at ({}, {}, {})",
        sound_name, song_description, x, y, z
    );
}

/// Translate Java sound event to Bedrock record sound name
///
/// Java uses "minecraft:music_disc.13", Bedrock uses "record.13"
fn translate_jukebox_sound(java_sound: &str) -> String {
    // Remove minecraft: prefix if present
    let sound = java_sound.strip_prefix("minecraft:").unwrap_or(java_sound);

    // Convert music_disc.X to record.X
    if let Some(disc_name) = sound.strip_prefix("music_disc.") {
        return format!("record.{}", disc_name);
    }

    // Fallback: try to use as-is with record. prefix
    format!("record.{}", sound)
}

/// Fallback jukebox data for unknown registry IDs
fn fallback_jukebox_data(record_id: i32) -> (&'static str, &'static str) {
    match record_id {
        0 => ("record.13", "C418 - 13"),
        1 => ("record.cat", "C418 - cat"),
        2 => ("record.blocks", "C418 - blocks"),
        3 => ("record.chirp", "C418 - chirp"),
        4 => ("record.far", "C418 - far"),
        5 => ("record.mall", "C418 - mall"),
        6 => ("record.mellohi", "C418 - mellohi"),
        7 => ("record.stal", "C418 - stal"),
        8 => ("record.strad", "C418 - strad"),
        9 => ("record.ward", "C418 - ward"),
        10 => ("record.11", "C418 - 11"),
        11 => ("record.wait", "C418 - wait"),
        12 => ("record.otherside", "Lena Raine - otherside"),
        13 => ("record.5", "Samuel Åberg - 5"),
        14 => ("record.pigstep", "Lena Raine - Pigstep"),
        15 => ("record.relic", "Aaron Cherof - Relic"),
        16 => ("record.creator", "Lena Raine - Creator"),
        17 => ("record.creator_music_box", "Lena Raine - Creator (Music Box)"),
        18 => ("record.precipice", "Aaron Cherof - Precipice"),
        _ => ("record.13", "Unknown Record"),
    }
}

/// Stop jukebox song at a position
fn stop_jukebox_song(session: &GeyserSession, x: i32, y: i32, z: i32) {
    // Get and remove the active record
    if let Some(sound_name) = session.world_cache().remove_active_record(x, y, z) {
        let stop_packet = StopSoundPacket::stop_sound(sound_name.clone());
        session.send_packet(&stop_packet);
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
            let stop_packet = StopSoundPacket::stop_sound(*sound);
            session.send_packet(&stop_packet);
        }
    }
}

/// Play a sound with custom volume and pitch
fn play_sound_with_pitch(session: &GeyserSession, sound: &str, pos: Vector3f, volume: f32, pitch: f32) {
    let sound_packet = PlaySoundPacket {
        sound: sound.to_string(),
        position: pos,
        volume,
        pitch,
        loop_count: 0,
        server_sound_handle: None,
    };
    session.send_packet(&sound_packet);
}

/// Spawn ominous trial spawner particles
///
/// This is needed because Bedrock has a bug where the particles don't spawn
/// for ominous trial spawner detection. See MCPE-181465.
fn spawn_ominous_trial_spawner_particles(session: &GeyserSession, pos: Vector3f) {
    use bedrock_protocol_rs::packet::SpawnParticleEffectPacket;

    // Get dimension ID from session (0=overworld, 1=nether, 2=end)
    let dimension_id = session.bedrock_dimension() as u8;

    let adjusted = Vector3f::new(pos.x - 0.5, pos.y - 0.75, pos.z - 0.5);

    let particle_packet = SpawnParticleEffectPacket {
        dimension_id,
        unique_entity_id: -1,
        position: adjusted,
        identifier: "minecraft:trial_spawner_detection_ominous".to_string(),
        molang_variables_json: None,
    };

    session.send_packet(&particle_packet);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_smoke_direction() {
        let pos = Vector3f::new(0.0, 0.0, 0.0);
        let (data, _) = smoke_direction_to_bedrock(0, pos); // Down
        assert_eq!(data, 4);
    }

    #[test]
    fn test_packet_creation() {
        // Create packet with raw event_id (2001 = ParticlesDestroyBlock)
        let packet = ClientboundLevelEventPacket {
            event_id: 2001,
            x: 100,
            y: 64,
            z: 200,
            data: 1, // block_state
            broadcast: false,
        };

        assert_eq!(packet.x, 100);

        // Parse and verify event
        let event = LevelEvent::from_id_and_data(packet.event_id, packet.data);
        if let LevelEvent::ParticlesDestroyBlock { block_state } = event {
            assert_eq!(block_state, 1);
        } else {
            panic!("Expected ParticlesDestroyBlock");
        }
    }

    #[test]
    fn test_event_parsing() {
        // Test various event IDs
        assert!(matches!(
            LevelEvent::from_id_and_data(1010, 5),
            LevelEvent::SoundPlayJukeboxSong { record_id: 5 }
        ));
        assert!(matches!(
            LevelEvent::from_id_and_data(1011, 0),
            LevelEvent::SoundStopJukeboxSong
        ));
        assert!(matches!(
            LevelEvent::from_id_and_data(3000, 0),
            LevelEvent::AnimationEndGatewaySpawn
        ));
    }
}
