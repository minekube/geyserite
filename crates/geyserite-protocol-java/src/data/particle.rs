//! Particle data types
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/level/particle/
//! Link: https://github.com/GeyserMC/MCProtocolLib/tree/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/level/particle

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::data::{read_item_stack_template, write_item_stack_template, ItemStackTemplate};
use crate::error::{JavaProtocolError, Result};
use crate::packet::{read_enum, read_list, read_varint, write_list, write_varint};
use crate::packets::clientbound::BlockPos;

/// Particle types
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/level/particle/ParticleType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ParticleType {
    AngryVillager = 0,
    Block = 1,
    BlockMarker = 2,
    Bubble = 3,
    SulfurBubbles = 4,
    NoxiousGas = 5,
    NoxiousGasCloud = 6,
    Geyser = 7,
    GeyserBase = 8,
    GeyserPoof = 9,
    GeyserPlume = 10,
    Cloud = 11,
    CopperFireFlame = 12,
    Crit = 13,
    DamageIndicator = 14,
    DragonBreath = 15,
    DrippingLava = 16,
    FallingLava = 17,
    LandingLava = 18,
    DrippingWater = 19,
    FallingWater = 20,
    Dust = 21,
    DustColorTransition = 22,
    Effect = 23,
    ElderGuardian = 24,
    EnchantedHit = 25,
    Enchant = 26,
    EndRod = 27,
    EntityEffect = 28,
    ExplosionEmitter = 29,
    Explosion = 30,
    Gust = 31,
    SmallGust = 32,
    GustEmitterLarge = 33,
    GustEmitterSmall = 34,
    SonicBoom = 35,
    FallingDust = 36,
    Firework = 37,
    Fishing = 38,
    Flame = 39,
    Infested = 40,
    CherryLeaves = 41,
    PaleOakLeaves = 42,
    TintedLeaves = 43,
    SculkSoul = 44,
    SculkCharge = 45,
    SculkChargePop = 46,
    SoulFireFlame = 47,
    Soul = 48,
    Flash = 49,
    HappyVillager = 50,
    Composter = 51,
    Heart = 52,
    InstantEffect = 53,
    Item = 54,
    Vibration = 55,
    Trail = 56,
    PauseMobGrowth = 57,
    ResetMobGrowth = 58,
    ItemSlime = 59,
    ItemCobweb = 60,
    ItemSnowball = 61,
    LargeSmoke = 62,
    Lava = 63,
    Mycelium = 64,
    Note = 65,
    Poof = 66,
    Portal = 67,
    Rain = 68,
    Smoke = 69,
    WhiteSmoke = 70,
    Sneeze = 71,
    Spit = 72,
    SquidInk = 73,
    SweepAttack = 74,
    TotemOfUndying = 75,
    Underwater = 76,
    Splash = 77,
    Witch = 78,
    BubblePop = 79,
    CurrentDown = 80,
    BubbleColumnUp = 81,
    Nautilus = 82,
    Dolphin = 83,
    CampfireCosySmoke = 84,
    CampfireSignalSmoke = 85,
    DrippingHoney = 86,
    FallingHoney = 87,
    LandingHoney = 88,
    FallingNectar = 89,
    FallingSporeBlossom = 90,
    Ash = 91,
    CrimsonSpore = 92,
    WarpedSpore = 93,
    SporeBlossomAir = 94,
    DrippingObsidianTear = 95,
    FallingObsidianTear = 96,
    LandingObsidianTear = 97,
    ReversePortal = 98,
    WhiteAsh = 99,
    SmallFlame = 100,
    Snowflake = 101,
    DrippingDripstoneLava = 102,
    FallingDripstoneLava = 103,
    DrippingDripstoneWater = 104,
    FallingDripstoneWater = 105,
    GlowSquidInk = 106,
    Glow = 107,
    WaxOn = 108,
    WaxOff = 109,
    ElectricSpark = 110,
    Scrape = 111,
    Shriek = 112,
    EggCrack = 113,
    DustPlume = 114,
    TrialSpawnerDetectedPlayer = 115,
    TrialSpawnerDetectedPlayerOminous = 116,
    VaultConnection = 117,
    DustPillar = 118,
    OminousSpawning = 119,
    RaidOmen = 120,
    TrialOmen = 121,
    BlockCrumble = 122,
    Firefly = 123,
    SulfurCubeGoo = 124,
}

impl ParticleType {
    /// Convert from raw ID
    pub fn from_id(id: i32) -> Option<Self> {
        // Use a range check since we have sequential IDs
        if (0..=124).contains(&id) {
            // SAFETY: We've verified the value is in range
            Some(unsafe { std::mem::transmute::<i32, ParticleType>(id) })
        } else {
            None
        }
    }

    /// Get the raw ID
    pub fn id(&self) -> i32 {
        *self as i32
    }
}

/// Where a vibration goes to
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/level/particle/positionsource/
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PositionSource {
    Block(BlockPos),
    Entity { entity_id: i32, y_offset: f32 },
}

impl PositionSource {
    fn read(buf: &mut Bytes) -> Result<Self> {
        match read_varint(buf)? {
            0 => Ok(Self::Block(BlockPos::read(buf)?)),
            1 => Ok(Self::Entity { entity_id: read_varint(buf)?, y_offset: buf.try_get_f32()? }),
            id => Err(JavaProtocolError::Decoding(format!("Unknown position source {id}"))),
        }
    }

    fn write(&self, buf: &mut BytesMut) {
        match self {
            Self::Block(position) => {
                write_varint(buf, 0);
                position.write(buf);
            }
            Self::Entity { entity_id, y_offset } => {
                write_varint(buf, 1);
                write_varint(buf, *entity_id);
                buf.put_f32(*y_offset);
            }
        }
    }
}

/// Particle data - varies by particle type. Colors are packed as in Java.
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/level/particle/ParticleData.java
#[derive(Debug, Clone, PartialEq)]
pub enum ParticleData {
    /// No additional data
    None,
    /// Block state ID
    Block(i32),
    Geyser { water_blocks: i32 },
    GeyserBase { water_blocks: i32, burst_impulse_base: f32 },
    Power(f32),
    Dust { color: i32, scale: f32 },
    DustColorTransition { color: i32, new_color: i32, scale: f32 },
    Spell { color: i32, power: f32 },
    Color(i32),
    Item(ItemStackTemplate),
    SculkCharge { roll: f32 },
    /// Delay in ticks
    Shriek(i32),
    Trail { target_x: f64, target_y: f64, target_z: f64, color: i32, duration: i32 },
    Vibration { source: PositionSource, arrival_ticks: i32 },
}

impl ParticleData {
    /// Ported from: `MinecraftTypes.readParticleData`
    fn read(buf: &mut Bytes, particle_type: ParticleType) -> Result<Self> {
        use ParticleType as Type;
        Ok(match particle_type {
            Type::Block
            | Type::BlockMarker
            | Type::FallingDust
            | Type::DustPillar
            | Type::BlockCrumble => Self::Block(read_varint(buf)?),
            Type::Geyser | Type::GeyserPlume => Self::Geyser { water_blocks: buf.try_get_i32()? },
            Type::GeyserBase | Type::GeyserPoof => Self::GeyserBase {
                water_blocks: buf.try_get_i32()?,
                burst_impulse_base: buf.try_get_f32()?,
            },
            Type::DragonBreath => Self::Power(buf.try_get_f32()?),
            Type::Dust => Self::Dust { color: buf.try_get_i32()?, scale: buf.try_get_f32()? },
            Type::DustColorTransition => Self::DustColorTransition {
                color: buf.try_get_i32()?,
                new_color: buf.try_get_i32()?,
                scale: buf.try_get_f32()?,
            },
            Type::Effect | Type::InstantEffect => {
                Self::Spell { color: buf.try_get_i32()?, power: buf.try_get_f32()? }
            }
            Type::EntityEffect | Type::TintedLeaves | Type::Flash => Self::Color(buf.try_get_i32()?),
            Type::Item => Self::Item(read_item_stack_template(buf)?),
            Type::SculkCharge => Self::SculkCharge { roll: buf.try_get_f32()? },
            Type::Shriek => Self::Shriek(read_varint(buf)?),
            Type::Trail => Self::Trail {
                target_x: buf.try_get_f64()?,
                target_y: buf.try_get_f64()?,
                target_z: buf.try_get_f64()?,
                color: buf.try_get_i32()?,
                duration: read_varint(buf)?,
            },
            Type::Vibration => Self::Vibration {
                source: PositionSource::read(buf)?,
                arrival_ticks: read_varint(buf)?,
            },
            _ => Self::None,
        })
    }

    /// Writes what `read` reads. Java's own writer skips some of the data, which it never sends.
    ///
    /// Ported from: `MinecraftTypes.writeParticleData`
    fn write(&self, buf: &mut BytesMut) {
        match self {
            Self::None => {}
            Self::Block(value) | Self::Shriek(value) => write_varint(buf, *value),
            Self::Geyser { water_blocks: value } | Self::Color(value) => buf.put_i32(*value),
            Self::Power(value) | Self::SculkCharge { roll: value } => buf.put_f32(*value),
            Self::GeyserBase { water_blocks: value, burst_impulse_base: float }
            | Self::Dust { color: value, scale: float }
            | Self::Spell { color: value, power: float } => {
                buf.put_i32(*value);
                buf.put_f32(*float);
            }
            Self::DustColorTransition { color, new_color, scale } => {
                buf.put_i32(*color);
                buf.put_i32(*new_color);
                buf.put_f32(*scale);
            }
            Self::Item(item) => write_item_stack_template(buf, item),
            Self::Trail { target_x, target_y, target_z, color, duration } => {
                buf.put_f64(*target_x);
                buf.put_f64(*target_y);
                buf.put_f64(*target_z);
                buf.put_i32(*color);
                write_varint(buf, *duration);
            }
            Self::Vibration { source, arrival_ticks } => {
                source.write(buf);
                write_varint(buf, *arrival_ticks);
            }
        }
    }
}

/// Particle - type and associated data
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/level/particle/Particle.java
#[derive(Debug, Clone, PartialEq)]
pub struct Particle {
    pub particle_type: ParticleType,
    pub data: ParticleData,
}

impl Particle {
    /// Create a new particle with no data
    pub fn new(particle_type: ParticleType) -> Self {
        Self::with_data(particle_type, ParticleData::None)
    }

    /// Create a new particle with data
    pub fn with_data(particle_type: ParticleType, data: ParticleData) -> Self {
        Self {
            particle_type,
            data,
        }
    }

    /// Read a particle from the buffer
    pub fn read(buf: &mut Bytes) -> Result<Self> {
        let particle_type = read_enum(buf, "particle", ParticleType::from_id)?;
        Ok(Self {
            particle_type,
            data: ParticleData::read(buf, particle_type)?,
        })
    }

    /// Write a particle to the buffer
    pub fn write(&self, buf: &mut BytesMut) {
        write_varint(buf, self.particle_type.id());
        self.data.write(buf);
    }
}

/// Block particle info for explosion weighted list
#[derive(Debug, Clone, PartialEq)]
pub struct BlockParticleInfo {
    pub particle: Particle,
    pub scaling: f32,
    pub speed: f32,
}

impl BlockParticleInfo {
    pub fn read(buf: &mut Bytes) -> Result<Self> {
        Ok(Self {
            particle: Particle::read(buf)?,
            scaling: buf.try_get_f32()?,
            speed: buf.try_get_f32()?,
        })
    }

    pub fn write(&self, buf: &mut BytesMut) {
        self.particle.write(buf);
        buf.put_f32(self.scaling);
        buf.put_f32(self.speed);
    }
}

/// Weighted list entry
#[derive(Debug, Clone, PartialEq)]
pub struct WeightedEntry<T> {
    pub data: T,
    pub weight: i32,
}

/// Weighted list for random selection
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/WeightedList.java
#[derive(Debug, Clone, PartialEq)]
pub struct WeightedList<T> {
    pub entries: Vec<WeightedEntry<T>>,
}

impl<T> Default for WeightedList<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> WeightedList<T> {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn read<F>(buf: &mut Bytes, read_fn: F) -> Result<Self>
    where
        F: Fn(&mut Bytes) -> Result<T>,
    {
        let entries = read_list(buf, |buf| {
            Ok(WeightedEntry { data: read_fn(buf)?, weight: read_varint(buf)? })
        })?;
        Ok(Self { entries })
    }

    pub fn write<F>(&self, buf: &mut BytesMut, write_fn: F)
    where
        F: Fn(&mut BytesMut, &T),
    {
        write_list(buf, &self.entries, |buf, entry| {
            write_fn(buf, &entry.data);
            write_varint(buf, entry.weight);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(bytes: &[u8], particle_type: ParticleType, data: ParticleData) {
        let mut buf = Bytes::copy_from_slice(bytes);
        let particle = Particle::read(&mut buf).unwrap();
        assert!(buf.is_empty(), "{particle:?} left {buf:?}");
        assert_eq!(particle, Particle::with_data(particle_type, data));
        let mut written = BytesMut::new();
        particle.write(&mut written);
        assert_eq!(written, bytes);
        // Data that ends too early is refused
        for end in 0..bytes.len() {
            assert!(Particle::read(&mut Bytes::copy_from_slice(&bytes[..end])).is_err());
        }
    }

    #[test]
    fn particles_have_the_data_of_java() {
        let one = 1f32.to_be_bytes();
        let with = |start: &[u8], end: &[u8]| [start, end].concat();
        check(&[62], ParticleType::LargeSmoke, ParticleData::None);
        for (id, particle_type) in [
            (1, ParticleType::Block),
            (2, ParticleType::BlockMarker),
            (36, ParticleType::FallingDust),
            (118, ParticleType::DustPillar),
            (122, ParticleType::BlockCrumble),
        ] {
            check(&[id, 0x80, 0x01], particle_type, ParticleData::Block(128));
        }
        for (id, particle_type) in [(7, ParticleType::Geyser), (10, ParticleType::GeyserPlume)] {
            check(&[id, 0, 0, 0, 4], particle_type, ParticleData::Geyser { water_blocks: 4 });
        }
        for (id, particle_type) in [(8, ParticleType::GeyserBase), (9, ParticleType::GeyserPoof)] {
            let data = ParticleData::GeyserBase { water_blocks: 4, burst_impulse_base: 1.0 };
            check(&with(&[id, 0, 0, 0, 4], &one), particle_type, data);
        }
        check(&with(&[15], &one), ParticleType::DragonBreath, ParticleData::Power(1.0));
        let dust = ParticleData::Dust { color: 0x00FF_8001, scale: 1.0 };
        check(&with(&[21, 0, 0xFF, 0x80, 1], &one), ParticleType::Dust, dust);
        check(
            &with(&[22, 0, 0xFF, 0x80, 1, 0, 0, 0, 2], &one),
            ParticleType::DustColorTransition,
            ParticleData::DustColorTransition { color: 0x00FF_8001, new_color: 2, scale: 1.0 },
        );
        for (id, particle_type) in [(23, ParticleType::Effect), (53, ParticleType::InstantEffect)] {
            let data = ParticleData::Spell { color: 3, power: 1.0 };
            check(&with(&[id, 0, 0, 0, 3], &one), particle_type, data);
        }
        for (id, particle_type) in [
            (28, ParticleType::EntityEffect),
            (43, ParticleType::TintedLeaves),
            (49, ParticleType::Flash),
        ] {
            check(&[id, 0xFF, 0, 0, 3], particle_type, ParticleData::Color(0xFF00_0003_u32 as i32));
        }
        check(&with(&[45], &one), ParticleType::SculkCharge, ParticleData::SculkCharge { roll: 1.0 });
        check(&[112, 5], ParticleType::Shriek, ParticleData::Shriek(5));
        let target = [12.5f64.to_be_bytes(), (-8.25f64).to_be_bytes(), 0.75f64.to_be_bytes()].concat();
        check(
            &with(&with(&[56], &target), &[0, 0x12, 0x34, 0x56, 47]),
            ParticleType::Trail,
            ParticleData::Trail {
                target_x: 12.5,
                target_y: -8.25,
                target_z: 0.75,
                color: 0x12_34_56,
                duration: 47,
            },
        );
    }

    #[test]
    fn an_item_particle_keeps_its_item() {
        // Item 7, five of them, with a damage of 3 and without an item model
        let bytes = [54, 7, 5, 1, 1, 3, 3, 10];
        let mut buf = Bytes::copy_from_slice(&bytes);
        let particle = Particle::read(&mut buf).unwrap();
        assert!(buf.is_empty());
        let ParticleData::Item(item) = &particle.data else { panic!("{particle:?}") };
        assert_eq!((item.item_id, item.count), (7, 5));
        assert_eq!(item.data_components.get_int(crate::data::DataComponentType::Damage), Some(3));
        let mut written = BytesMut::new();
        particle.write(&mut written);
        assert_eq!(written, bytes.as_slice());
    }

    #[test]
    fn a_vibration_goes_to_a_block_or_an_entity() {
        // x << 38 | z << 12 | y & 0xFFF
        let position = (-3i64 << 38) | (5 << 12) | 0xFFE;
        check(
            &[&[55, 0], position.to_be_bytes().as_slice(), &[20]].concat(),
            ParticleType::Vibration,
            ParticleData::Vibration {
                source: PositionSource::Block(BlockPos::new(-3, -2, 5)),
                arrival_ticks: 20,
            },
        );
        check(
            &[&[55, 1, 9], 1.5f32.to_be_bytes().as_slice(), &[20]].concat(),
            ParticleType::Vibration,
            ParticleData::Vibration {
                source: PositionSource::Entity { entity_id: 9, y_offset: 1.5 },
                arrival_ticks: 20,
            },
        );
        assert!(Particle::read(&mut Bytes::from_static(&[55, 2, 0, 0, 0, 0, 0])).is_err());
    }

    #[test]
    fn an_unknown_particle_is_refused() {
        assert!(Particle::read(&mut Bytes::from_static(&[125])).is_err());
    }
}
