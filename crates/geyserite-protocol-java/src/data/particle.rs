//! Particle data types
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/level/particle/
//! Link: https://github.com/GeyserMC/MCProtocolLib/tree/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/level/particle

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::error::Result;
use crate::packet::{read_varint, write_varint};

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

/// Particle data - varies by particle type
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/level/particle/ParticleData.java
#[derive(Debug, Clone)]
pub enum ParticleData {
    /// No additional data
    None,
    /// Block state ID (for BLOCK, BLOCK_MARKER, FALLING_DUST, DUST_PILLAR, BLOCK_CRUMBLE)
    Block(i32),
    /// Dust particle color and scale
    Dust {
        red: f32,
        green: f32,
        blue: f32,
        scale: f32,
    },
    /// Dust color transition
    DustColorTransition {
        red: f32,
        green: f32,
        blue: f32,
        scale: f32,
        to_red: f32,
        to_green: f32,
        to_blue: f32,
    },
    /// Item stack (simplified - just slot data)
    Item(Vec<u8>),
    /// Entity effect color
    EntityEffect(i32),
    /// Sculk charge angle
    SculkCharge(f32),
    /// Vibration destination
    Vibration {
        position_type: i32,
        block_pos: Option<(i32, i32, i32)>,
        entity_id: Option<i32>,
        entity_eye_height: Option<f32>,
        ticks: i32,
    },
    /// Shriek delay
    Shriek(i32),
    /// Trail destination and color
    Trail {
        target_x: f64,
        target_y: f64,
        target_z: f64,
        color: i32,
        duration: i32,
    },
}

/// Particle - type and associated data
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/level/particle/Particle.java
#[derive(Debug, Clone)]
pub struct Particle {
    pub particle_type: ParticleType,
    pub data: ParticleData,
}

impl Particle {
    /// Create a new particle with no data
    pub fn new(particle_type: ParticleType) -> Self {
        Self {
            particle_type,
            data: ParticleData::None,
        }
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
        let type_id = read_varint(buf)?;
        let particle_type = ParticleType::from_id(type_id).unwrap_or(ParticleType::Poof);

        let data = match particle_type {
            ParticleType::Block
            | ParticleType::BlockMarker
            | ParticleType::FallingDust
            | ParticleType::DustPillar
            | ParticleType::BlockCrumble => {
                ParticleData::Block(read_varint(buf)?)
            }
            ParticleType::Dust => {
                let red = buf.get_f32();
                let green = buf.get_f32();
                let blue = buf.get_f32();
                let scale = buf.get_f32();
                ParticleData::Dust {
                    red,
                    green,
                    blue,
                    scale,
                }
            }
            ParticleType::DustColorTransition => {
                let red = buf.get_f32();
                let green = buf.get_f32();
                let blue = buf.get_f32();
                let scale = buf.get_f32();
                let to_red = buf.get_f32();
                let to_green = buf.get_f32();
                let to_blue = buf.get_f32();
                ParticleData::DustColorTransition {
                    red,
                    green,
                    blue,
                    scale,
                    to_red,
                    to_green,
                    to_blue,
                }
            }
            // Ported from: MinecraftTypes.java's particle data reader -
            // `case ENTITY_EFFECT, TINTED_LEAVES, FLASH -> new ColorParticleData(buf.readInt())`.
            // All three share the same packed-RGB wire shape.
            ParticleType::EntityEffect | ParticleType::TintedLeaves | ParticleType::Flash => {
                ParticleData::EntityEffect(buf.get_i32())
            }
            ParticleType::SculkCharge => {
                ParticleData::SculkCharge(buf.get_f32())
            }
            ParticleType::Shriek => {
                ParticleData::Shriek(read_varint(buf)?)
            }
            ParticleType::Vibration => {
                let position_type = read_varint(buf)?;
                let (block_pos, entity_id, entity_eye_height) = if position_type == 0 {
                    // Block position
                    let x = buf.get_i32();
                    let y = buf.get_i32();
                    let z = buf.get_i32();
                    (Some((x, y, z)), None, None)
                } else {
                    // Entity
                    let entity_id = read_varint(buf)?;
                    let eye_height = buf.get_f32();
                    (None, Some(entity_id), Some(eye_height))
                };
                let ticks = read_varint(buf)?;
                ParticleData::Vibration {
                    position_type,
                    block_pos,
                    entity_id,
                    entity_eye_height,
                    ticks,
                }
            }
            ParticleType::Trail => {
                let target_x = buf.get_f64();
                let target_y = buf.get_f64();
                let target_z = buf.get_f64();
                let color = buf.get_i32();
                let duration = read_varint(buf)?;
                ParticleData::Trail {
                    target_x,
                    target_y,
                    target_z,
                    color,
                    duration,
                }
            }
            ParticleType::Item => {
                // Item slot format: count VarInt, if > 0: item_id VarInt, then component patch
                let count = read_varint(buf)?;
                if count > 0 {
                    // Has item - read item ID
                    let _item_id = read_varint(buf)?;
                    // Skip component data patch using the proper component skipper
                    crate::data::skip_data_component_patch(buf)
                        .map_err(|e| crate::error::JavaProtocolError::Decoding(format!(
                            "Failed to skip particle item components: {e}"
                        )))?;
                }
                ParticleData::Item(vec![])
            }
            _ => ParticleData::None,
        };

        Ok(Self {
            particle_type,
            data,
        })
    }

    /// Write a particle to the buffer
    pub fn write(&self, buf: &mut BytesMut) {
        write_varint(buf, self.particle_type.id());

        match &self.data {
            ParticleData::None => {}
            ParticleData::Block(block_state) => {
                write_varint(buf, *block_state);
            }
            ParticleData::Dust {
                red,
                green,
                blue,
                scale,
            } => {
                buf.put_f32(*red);
                buf.put_f32(*green);
                buf.put_f32(*blue);
                buf.put_f32(*scale);
            }
            ParticleData::DustColorTransition {
                red,
                green,
                blue,
                scale,
                to_red,
                to_green,
                to_blue,
            } => {
                buf.put_f32(*red);
                buf.put_f32(*green);
                buf.put_f32(*blue);
                buf.put_f32(*scale);
                buf.put_f32(*to_red);
                buf.put_f32(*to_green);
                buf.put_f32(*to_blue);
            }
            ParticleData::EntityEffect(color) => {
                buf.put_i32(*color);
            }
            ParticleData::SculkCharge(angle) => {
                buf.put_f32(*angle);
            }
            ParticleData::Shriek(delay) => {
                write_varint(buf, *delay);
            }
            ParticleData::Vibration {
                position_type,
                block_pos,
                entity_id,
                entity_eye_height,
                ticks,
            } => {
                write_varint(buf, *position_type);
                if *position_type == 0 {
                    if let Some((x, y, z)) = block_pos {
                        buf.put_i32(*x);
                        buf.put_i32(*y);
                        buf.put_i32(*z);
                    }
                } else {
                    if let Some(id) = entity_id {
                        write_varint(buf, *id);
                    }
                    if let Some(height) = entity_eye_height {
                        buf.put_f32(*height);
                    }
                }
                write_varint(buf, *ticks);
            }
            ParticleData::Trail {
                target_x,
                target_y,
                target_z,
                color,
                duration,
            } => {
                buf.put_f64(*target_x);
                buf.put_f64(*target_y);
                buf.put_f64(*target_z);
                buf.put_i32(*color);
                write_varint(buf, *duration);
            }
            ParticleData::Item(_) => {
                // Write empty item slot
                write_varint(buf, 0);
            }
        }
    }
}

/// Block particle info for explosion weighted list
#[derive(Debug, Clone)]
pub struct BlockParticleInfo {
    pub particle: Particle,
    pub scaling: f32,
    pub speed: f32,
}

impl BlockParticleInfo {
    pub fn read(buf: &mut Bytes) -> Result<Self> {
        let particle = Particle::read(buf)?;
        let scaling = buf.get_f32();
        let speed = buf.get_f32();
        Ok(Self {
            particle,
            scaling,
            speed,
        })
    }

    pub fn write(&self, buf: &mut BytesMut) {
        self.particle.write(buf);
        buf.put_f32(self.scaling);
        buf.put_f32(self.speed);
    }
}

#[cfg(test)]
mod tests {
    use bytes::BytesMut;

    use super::{Particle, ParticleData, ParticleType};

    #[test]
    fn trail_particle_preserves_duration_on_the_wire() {
        // MCProtocolLib's TRAIL codec is target (three doubles), RGB int, then duration VarInt.
        let particle = Particle::with_data(
            ParticleType::Trail,
            ParticleData::Trail {
                target_x: 12.5,
                target_y: -8.25,
                target_z: 0.75,
                color: 0x12_34_56,
                duration: 47,
            },
        );

        let mut encoded = BytesMut::new();
        particle.write(&mut encoded);
        let decoded = Particle::read(&mut encoded.freeze()).unwrap();

        assert_eq!(decoded.particle_type, ParticleType::Trail);
        match decoded.data {
            ParticleData::Trail {
                target_x,
                target_y,
                target_z,
                color,
                duration,
            } => {
                assert_eq!((target_x, target_y, target_z), (12.5, -8.25, 0.75));
                assert_eq!(color, 0x12_34_56);
                assert_eq!(duration, 47);
            }
            data => panic!("expected TRAIL data, got {data:?}"),
        }
    }
}

/// Weighted list entry
#[derive(Debug, Clone)]
pub struct WeightedEntry<T> {
    pub data: T,
    pub weight: i32,
}

/// Weighted list for random selection
#[derive(Debug, Clone)]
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
        let count = read_varint(buf)?;
        let mut entries = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let weight = read_varint(buf)?;
            let data = read_fn(buf)?;
            entries.push(WeightedEntry { data, weight });
        }
        Ok(Self { entries })
    }

    pub fn write<F>(&self, buf: &mut BytesMut, write_fn: F)
    where
        F: Fn(&mut BytesMut, &T),
    {
        write_varint(buf, self.entries.len() as i32);
        for entry in &self.entries {
            write_varint(buf, entry.weight);
            write_fn(buf, &entry.data);
        }
    }
}
