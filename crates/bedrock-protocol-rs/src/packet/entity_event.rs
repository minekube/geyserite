//! Entity event packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/EntityEventPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/EntityEventPacket.java
//!
//! Packet ID: 27

use bytes::{Buf, BufMut, Bytes, BytesMut};
use crate::packet::VersionedPacket;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Entity event type
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/entity/EntityEventType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum EntityEventType {
    #[default]
    None = 0,
    Jump = 1,
    Hurt = 2,
    Death = 3,
    AttackStart = 4,
    AttackStop = 5,
    TameFailed = 6,
    TameSucceeded = 7,
    ShakeWetness = 8,
    UseItem = 9,
    EatGrass = 10,
    FishHookBubble = 11,
    FishHookPosition = 12,
    FishHookTime = 13,
    FishHookTease = 14,
    SquidFleeing = 15,
    ZombieVillagerCure = 16,
    PlayAmbient = 17,
    Respawn = 18,
    GolemFlowerOffer = 19,
    GolemFlowerWithdraw = 20,
    VillagerAngry = 21,
    LoveParticles = 22,
    VillagerHappy = 23,
    WitchHatMagic = 24,
    FireworkExplode = 25,
    InLoveHearts = 26,
    SilverfishMergeWithStone = 27,
    GuardianAttackAnimation = 28,
    WitchDrinkPotion = 29,
    WitchThrowPotion = 30,
    PrimeTntMinecart = 31,
    PrimeCreeper = 32,
    AirSupply = 33,
    PlayerAddXpLevels = 34,
    ElderGuardianCurse = 35,
    AgentArmSwing = 36,
    EnderDragonDeath = 37,
    DustParticles = 38,
    ArrowShake = 39,
    EatingItem = 57,
    BabyAnimalFeed = 60,
    DeathSmokeCloud = 61,
    CompleteTrade = 62,
    RemoveLeash = 63,
    Caravan = 64,
    ConsumeTotem = 65,
    CheckTreasureHunterAchievement = 66,
    EntitySpawn = 67,
    DragonFlaming = 68,
    UpdateItemStackSize = 69,
    StartSwimming = 70,
    BalloonPop = 71,
    TreasureHunt = 72,
    SummonAgent = 73,
    FinishedChargingItem = 74,
    LandedOnGround = 75,
    EntityGrowUp = 76,
    VibrationDetected = 77,
    DrinkMilk = 78,
    /// @since v859
    ShakeWetnessStop = 79,
    /// @since v897
    KineticDamageDealt = 80,
}

impl EntityEventType {
    /// Convert from u8
    pub fn from_u8(value: u8) -> Self {
        match value {
            0 => Self::None,
            1 => Self::Jump,
            2 => Self::Hurt,
            3 => Self::Death,
            4 => Self::AttackStart,
            5 => Self::AttackStop,
            6 => Self::TameFailed,
            7 => Self::TameSucceeded,
            8 => Self::ShakeWetness,
            9 => Self::UseItem,
            10 => Self::EatGrass,
            11 => Self::FishHookBubble,
            12 => Self::FishHookPosition,
            13 => Self::FishHookTime,
            14 => Self::FishHookTease,
            15 => Self::SquidFleeing,
            16 => Self::ZombieVillagerCure,
            17 => Self::PlayAmbient,
            18 => Self::Respawn,
            19 => Self::GolemFlowerOffer,
            20 => Self::GolemFlowerWithdraw,
            21 => Self::VillagerAngry,
            22 => Self::LoveParticles,
            23 => Self::VillagerHappy,
            24 => Self::WitchHatMagic,
            25 => Self::FireworkExplode,
            26 => Self::InLoveHearts,
            27 => Self::SilverfishMergeWithStone,
            28 => Self::GuardianAttackAnimation,
            29 => Self::WitchDrinkPotion,
            30 => Self::WitchThrowPotion,
            31 => Self::PrimeTntMinecart,
            32 => Self::PrimeCreeper,
            33 => Self::AirSupply,
            34 => Self::PlayerAddXpLevels,
            35 => Self::ElderGuardianCurse,
            36 => Self::AgentArmSwing,
            37 => Self::EnderDragonDeath,
            38 => Self::DustParticles,
            39 => Self::ArrowShake,
            57 => Self::EatingItem,
            60 => Self::BabyAnimalFeed,
            61 => Self::DeathSmokeCloud,
            62 => Self::CompleteTrade,
            63 => Self::RemoveLeash,
            64 => Self::Caravan,
            65 => Self::ConsumeTotem,
            66 => Self::CheckTreasureHunterAchievement,
            67 => Self::EntitySpawn,
            68 => Self::DragonFlaming,
            69 => Self::UpdateItemStackSize,
            70 => Self::StartSwimming,
            71 => Self::BalloonPop,
            72 => Self::TreasureHunt,
            73 => Self::SummonAgent,
            74 => Self::FinishedChargingItem,
            75 => Self::LandedOnGround,
            76 => Self::EntityGrowUp,
            77 => Self::VibrationDetected,
            78 => Self::DrinkMilk,
            79 => Self::ShakeWetnessStop,
            80 => Self::KineticDamageDealt,
            _ => Self::None,
        }
    }
}

/// Packet ID: 27
///
/// Sent to trigger an entity event animation or action.
/// Used for death animations, attack animations, eating, etc.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/EntityEventPacket.java
#[derive(Debug, Clone, Default)]
pub struct EntityEventPacket {
    /// The runtime entity ID of the entity
    pub runtime_entity_id: u64,

    /// The type of event
    pub event_type: EntityEventType,

    /// Event-specific data
    pub data: i32,
}

impl EntityEventPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 27;

    /// Create a new EntityEventPacket
    pub fn new(runtime_entity_id: u64, event_type: EntityEventType, data: i32) -> Self {
        Self {
            runtime_entity_id,
            event_type,
            data,
        }
    }

    /// Create a death event
    pub fn death(runtime_entity_id: u64) -> Self {
        Self::new(runtime_entity_id, EntityEventType::Death, 0)
    }

    /// Create a hurt event
    pub fn hurt(runtime_entity_id: u64) -> Self {
        Self::new(runtime_entity_id, EntityEventType::Hurt, 0)
    }
}

impl VersionedPacket for EntityEventPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        // Runtime entity ID as unsigned VarLong
        buf.write_unsigned_var_long(self.runtime_entity_id);

        // Event type as u8
        buf.put_u8(self.event_type as u8);

        // Data as signed VarInt
        buf.write_var_int(self.data);

        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let runtime_entity_id = buf.read_unsigned_var_long()?;

        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let event_type = EntityEventType::from_u8(buf.get_u8());

        let data = buf.read_var_int()?;

        Ok(Self {
            runtime_entity_id,
            event_type,
            data,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_entity_event_roundtrip() {
        let original = EntityEventPacket::new(12345, EntityEventType::Death, 42);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = EntityEventPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.runtime_entity_id, 12345);
        assert_eq!(decoded.event_type, EntityEventType::Death);
        assert_eq!(decoded.data, 42);
    }

    #[test]
    fn test_death_event() {
        let packet = EntityEventPacket::death(999);
        assert_eq!(packet.runtime_entity_id, 999);
        assert_eq!(packet.event_type, EntityEventType::Death);
        assert_eq!(packet.data, 0);
    }

    #[test]
    fn test_hurt_event() {
        let packet = EntityEventPacket::hurt(123);
        assert_eq!(packet.runtime_entity_id, 123);
        assert_eq!(packet.event_type, EntityEventType::Hurt);
        assert_eq!(packet.data, 0);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(EntityEventPacket::packet_id(), 27);
        assert_eq!(EntityEventPacket::PACKET_ID, 27);
    }

    #[test]
    fn test_negative_data() {
        let original = EntityEventPacket::new(1, EntityEventType::AirSupply, -100);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = EntityEventPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.data, -100);
    }
}
