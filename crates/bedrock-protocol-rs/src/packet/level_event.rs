//! Level event packet
//!
//! World events like particles, sounds, and block effects.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/LevelEventPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/LevelEventPacket.java
//!
//! Packet ID: 25

use bytes::{Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::Vector3f;
use crate::types::{ParticleType, ProtocolError, VarIntRead, VarIntWrite};

/// Cloudburst's `LEVEL_EVENT_PARTICLE_TYPE` offset.
///
/// The particle type itself is selected through the versioned `PARTICLE_TYPES`
/// map, rather than an enum ordinal.
pub const LEVEL_EVENT_PARTICLE_TYPE: i32 = 0x4000;

/// Packet ID: 25
///
/// Triggers various world events like particles, sounds, and block effects.
/// The event_type is an integer ID from the LevelEvent enum in CloudburstMC.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/LevelEventPacket.java
#[derive(Debug, Clone, Default)]
pub struct LevelEventPacket {
    /// Event type ID (see level_events module for common values)
    pub event_type: i32,

    /// Position where the event occurs
    pub position: Vector3f,

    /// Event-specific data value
    pub data: i32,
}

impl BedrockPacket for LevelEventPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::LevelEvent
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for LevelEventPacket {
    fn packet_id() -> u32 {
        25
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.write_var_int(self.event_type);
        buf.write_float_le(self.position.x);
        buf.write_float_le(self.position.y);
        buf.write_float_le(self.position.z);
        buf.write_var_int(self.data);
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let event_type = buf.read_var_int()?;
        let x = buf.read_float_le()?;
        let y = buf.read_float_le()?;
        let z = buf.read_float_le()?;
        let position = Vector3f { x, y, z };
        let data = buf.read_var_int()?;

        Ok(Self {
            event_type,
            position,
            data,
        })
    }
}

impl LevelEventPacket {
    /// Create a new level event packet
    pub fn new(event_type: i32, position: Vector3f, data: i32) -> Self {
        Self {
            event_type,
            position,
            data,
        }
    }

    /// Create a particle effect at a position
    pub fn particle(event_type: i32, x: f32, y: f32, z: f32, data: i32) -> Self {
        Self::new(event_type, Vector3f::new(x, y, z), data)
    }

    /// Creates a level event that selects a particle through Cloudburst's
    /// versioned `PARTICLE_TYPES` map.
    ///
    /// This is the typed counterpart to [`Self::particle`] for events at
    /// `LEVEL_EVENT_PARTICLE_TYPE + particle_type_id`.
    pub fn particle_type(
        particle_type: ParticleType,
        x: f32,
        y: f32,
        z: f32,
        data: i32,
        version: i32,
    ) -> Result<Self, ProtocolError> {
        let particle_id = particle_type.id(version).ok_or_else(|| {
            ProtocolError::SerializeError(format!(
                "particle type {particle_type:?} is unavailable in Bedrock protocol {version}"
            ))
        })?;
        Ok(Self::particle(
            LEVEL_EVENT_PARTICLE_TYPE + particle_id,
            x,
            y,
            z,
            data,
        ))
    }

    /// Resolves a particle event through the exact particle type map for the
    /// specified Bedrock protocol version.
    pub fn particle_type_for_version(&self, version: i32) -> Option<ParticleType> {
        self.event_type
            .checked_sub(LEVEL_EVENT_PARTICLE_TYPE)
            .and_then(|particle_id| ParticleType::from_id(version, particle_id))
    }
}

/// Common level event IDs
///
/// Based on org/cloudburstmc/protocol/bedrock/data/LevelEvent.java
/// Note: These are the raw IDs as used in CloudburstMC TypeMap
pub mod level_events {
    // Sound events (1000-1099)
    pub const SOUND_CLICK: i32 = 1000;
    pub const SOUND_CLICK_FAIL: i32 = 1001;
    pub const SOUND_LAUNCH: i32 = 1002;
    pub const SOUND_DOOR_OPEN: i32 = 1003;
    pub const SOUND_FIZZ: i32 = 1004;
    pub const SOUND_FUSE: i32 = 1005;
    pub const SOUND_PLAY_RECORDING: i32 = 1006;
    pub const SOUND_GHAST_WARNING: i32 = 1007;
    pub const SOUND_GHAST_FIREBALL: i32 = 1008;
    pub const SOUND_BLAZE_FIREBALL: i32 = 1009;
    pub const SOUND_ZOMBIE_DOOR_BUMP: i32 = 1010;
    pub const SOUND_ZOMBIE_DOOR_CRASH: i32 = 1012;
    pub const SOUND_ZOMBIE_INFECTED: i32 = 1016;
    pub const SOUND_ZOMBIE_CONVERTED: i32 = 1017;
    pub const SOUND_ENDERMAN_TELEPORT: i32 = 1018;
    pub const SOUND_ANVIL_BROKEN: i32 = 1020;
    pub const SOUND_ANVIL_USED: i32 = 1021;
    pub const SOUND_ANVIL_LAND: i32 = 1022;
    pub const SOUND_INFINITY_ARROW_PICKUP: i32 = 1030;
    pub const SOUND_TELEPORT_ENDERPEARL: i32 = 1032;
    pub const SOUND_ITEMFRAME_ITEM_ADD: i32 = 1040;
    pub const SOUND_ITEMFRAME_BREAK: i32 = 1041;
    pub const SOUND_ITEMFRAME_PLACE: i32 = 1042;
    pub const SOUND_ITEMFRAME_ITEM_REMOVE: i32 = 1043;
    pub const SOUND_ITEMFRAME_ITEM_ROTATE: i32 = 1044;
    pub const SOUND_EXPERIENCE_ORB_PICKUP: i32 = 1051;
    pub const SOUND_TOTEM_USED: i32 = 1052;
    pub const SOUND_ARMOR_STAND_BREAK: i32 = 1060;
    pub const SOUND_ARMOR_STAND_HIT: i32 = 1061;
    pub const SOUND_ARMOR_STAND_LAND: i32 = 1062;
    pub const SOUND_ARMOR_STAND_PLACE: i32 = 1063;

    // Particle events (2000-2099)
    pub const PARTICLE_SHOOT: i32 = 2000;
    pub const PARTICLE_DESTROY_BLOCK: i32 = 2001;
    pub const PARTICLE_POTION_SPLASH: i32 = 2002;
    pub const PARTICLE_EYE_OF_ENDER_DEATH: i32 = 2003;
    pub const PARTICLE_MOB_BLOCK_SPAWN: i32 = 2004;
    pub const PARTICLE_CROP_GROWTH: i32 = 2005;
    pub const PARTICLE_SOUND_GUARDIAN_GHOST: i32 = 2006;
    pub const PARTICLE_DEATH_SMOKE: i32 = 2007;
    pub const PARTICLE_DENY_BLOCK: i32 = 2008;
    pub const PARTICLE_GENERIC_SPAWN: i32 = 2009;
    pub const PARTICLE_DRAGON_EGG: i32 = 2010;
    pub const PARTICLE_CROP_EATEN: i32 = 2011;
    pub const PARTICLE_CRIT: i32 = 2012;
    pub const PARTICLE_TELEPORT: i32 = 2013;
    pub const PARTICLE_CRACK_BLOCK: i32 = 2014;
    pub const PARTICLE_BUBBLES: i32 = 2015;
    pub const PARTICLE_EVAPORATE: i32 = 2016;
    pub const PARTICLE_DESTROY_ARMOR_STAND: i32 = 2017;
    pub const PARTICLE_BREAKING_EGG: i32 = 2018;
    pub const PARTICLE_DESTROY_EGG: i32 = 2019;
    pub const PARTICLE_EVAPORATE_WATER: i32 = 2020;
    pub const PARTICLE_DESTROY_BLOCK_NO_SOUND: i32 = 2021;
    pub const PARTICLE_KNOCKBACK_ROAR: i32 = 2022;
    pub const PARTICLE_TELEPORT_TRAIL: i32 = 2023;
    pub const PARTICLE_POINT_CLOUD: i32 = 2024;
    pub const PARTICLE_EXPLOSION: i32 = 2025;
    pub const PARTICLE_BLOCK_EXPLOSION: i32 = 2026;

    // Block events (3500-3699)
    pub const START_RAIN: i32 = 3001;
    pub const START_THUNDER: i32 = 3002;
    pub const STOP_RAIN: i32 = 3003;
    pub const STOP_THUNDER: i32 = 3004;
    pub const GLOBAL_PAUSE: i32 = 3005;
    pub const CAULDRON_EXPLODE: i32 = 3501;
    pub const CAULDRON_DYE_ARMOR: i32 = 3502;
    pub const CAULDRON_CLEAN_ARMOR: i32 = 3503;
    pub const CAULDRON_FILL_POTION: i32 = 3504;
    pub const CAULDRON_TAKE_POTION: i32 = 3505;
    pub const CAULDRON_FILL_WATER: i32 = 3506;
    pub const CAULDRON_TAKE_WATER: i32 = 3507;
    pub const CAULDRON_ADD_DYE: i32 = 3508;
    pub const CAULDRON_CLEAN_BANNER: i32 = 3509;
    pub const CAULDRON_FLUSH: i32 = 3510;

    // Block update events (3600-3699)
    pub const BLOCK_START_BREAK: i32 = 3600;
    pub const BLOCK_STOP_BREAK: i32 = 3601;
    pub const BLOCK_UPDATE_BREAK: i32 = 3602;
    // `LEVEL_EVENT_BLOCK` (3500) + 103..108, inserted by `Bedrock_v582.LEVEL_EVENTS`.
    pub const PARTICLE_BREAK_BLOCK_DOWN: i32 = 3603;
    pub const PARTICLE_BREAK_BLOCK_UP: i32 = 3604;
    pub const PARTICLE_BREAK_BLOCK_NORTH: i32 = 3605;
    pub const PARTICLE_BREAK_BLOCK_SOUTH: i32 = 3606;
    pub const PARTICLE_BREAK_BLOCK_WEST: i32 = 3607;
    pub const PARTICLE_BREAK_BLOCK_EAST: i32 = 3608;

    // Particle events (3610+)
    pub const PARTICLE_ELECTRIC_SPARK: i32 = 3610;

    // Sculk events (9800 range)
    pub const SCULK_CHARGE: i32 = 3600; // Uses LevelEventGenericPacket
    pub const SCULK_CHARGE_POP: i32 = 3601;
    pub const PARTICLE_SCULK_SHRIEK: i32 = 3602;

    // Animation events
    pub const ANIMATION_SPAWN_COBWEB: i32 = 3611;
    pub const ANIMATION_VAULT_ACTIVATE: i32 = 3612;
    pub const ANIMATION_VAULT_DEACTIVATE: i32 = 3613;
    pub const ANIMATION_VAULT_EJECT_ITEM: i32 = 3614;

    // Copper/wax events
    pub const PARTICLE_WAX_ON: i32 = 9800;
    pub const PARTICLE_WAX_OFF: i32 = 9801;
    pub const PARTICLE_SCRAPE: i32 = 9802;
    pub const PARTICLE_DRIPSTONE_DRIP: i32 = 9806;

    // UI events
    pub const ALL_PLAYERS_SLEEPING: i32 = 9803;
    pub const SLEEPING_PLAYERS: i32 = 9804;
    pub const JUMP_PREVENTED: i32 = 9810;

    // Dragon events
    pub const PARTICLE_DRAGON_DESTROY_BLOCK: i32 = 2027;

    // Trial spawner events
    pub const PARTICLE_TRIAL_SPAWNER_DETECTION: i32 = 3620;
    pub const PARTICLE_TRIAL_SPAWNER_DETECTION_CHARGED: i32 = 3621;
    pub const PARTICLE_TRIAL_SPAWNER_BECOME_CHARGED: i32 = 3622;
    pub const PARTICLE_TRIAL_SPAWNER_SPAWNING: i32 = 3623;
    pub const PARTICLE_TRIAL_SPAWNER_EJECTING: i32 = 3624;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_level_event_roundtrip() {
        let original = LevelEventPacket::particle(
            level_events::PARTICLE_DESTROY_BLOCK,
            100.5,
            64.0,
            -200.25,
            1, // block runtime ID
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LevelEventPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.event_type, level_events::PARTICLE_DESTROY_BLOCK);
        assert_eq!(decoded.position.x, 100.5);
        assert_eq!(decoded.position.y, 64.0);
        assert_eq!(decoded.position.z, -200.25);
        assert_eq!(decoded.data, 1);
    }

    #[test]
    fn test_sound_event() {
        let original = LevelEventPacket::new(
            level_events::SOUND_DOOR_OPEN,
            Vector3f::new(10.0, 20.0, 30.0),
            0,
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LevelEventPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.event_type, level_events::SOUND_DOOR_OPEN);
    }

    #[test]
    fn test_weather_event() {
        let original = LevelEventPacket::new(level_events::START_RAIN, Vector3f::default(), 10000);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LevelEventPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.event_type, level_events::START_RAIN);
        assert_eq!(decoded.data, 10000);
    }

    #[test]
    fn particle_type_map_has_the_v975_sulfur_cube_boundary() {
        assert!(
            LevelEventPacket::particle_type(ParticleType::SulfurCube, 1.0, 2.0, 3.0, 4, 924,)
                .is_err()
        );

        let packet =
            LevelEventPacket::particle_type(ParticleType::SulfurCube, 1.0, 2.0, 3.0, 4, 975)
                .unwrap();
        assert_eq!(packet.event_type, LEVEL_EVENT_PARTICLE_TYPE + 101);
        assert_eq!(packet.particle_type_for_version(924), None);
        assert_eq!(
            packet.particle_type_for_version(975),
            Some(ParticleType::SulfurCube)
        );

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 975).unwrap();
        let mut read_buf = buf.freeze();
        let decoded = LevelEventPacket::deserialize(&mut read_buf, 975).unwrap();
        assert_eq!(
            decoded.particle_type_for_version(975),
            Some(ParticleType::SulfurCube)
        );
    }
}
