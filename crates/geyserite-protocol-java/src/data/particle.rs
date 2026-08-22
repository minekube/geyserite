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
    Cloud = 4,
    CopperFireFlame = 5,
    Crit = 6,
    DamageIndicator = 7,
    DragonBreath = 8,
    DrippingLava = 9,
    FallingLava = 10,
    LandingLava = 11,
    DrippingWater = 12,
    FallingWater = 13,
    Dust = 14,
    DustColorTransition = 15,
    Effect = 16,
    ElderGuardian = 17,
    EnchantedHit = 18,
    Enchant = 19,
    EndRod = 20,
    EntityEffect = 21,
    ExplosionEmitter = 22,
    Explosion = 23,
    Gust = 24,
    SmallGust = 25,
    GustEmitterLarge = 26,
    GustEmitterSmall = 27,
    SonicBoom = 28,
    FallingDust = 29,
    Firework = 30,
    Fishing = 31,
    Flame = 32,
    Infested = 33,
    CherryLeaves = 34,
    PaleOakLeaves = 35,
    TintedLeaves = 36,
    SculkSoul = 37,
    SculkCharge = 38,
    SculkChargePop = 39,
    SoulFireFlame = 40,
    Soul = 41,
    Flash = 42,
    HappyVillager = 43,
    Composter = 44,
    Heart = 45,
    InstantEffect = 46,
    Item = 47,
    Vibration = 48,
    Trail = 49,
    ItemSlime = 50,
    ItemCobweb = 51,
    ItemSnowball = 52,
    LargeSmoke = 53,
    Lava = 54,
    Mycelium = 55,
    Note = 56,
    Poof = 57,
    Portal = 58,
    Rain = 59,
    Smoke = 60,
    WhiteSmoke = 61,
    Sneeze = 62,
    Spit = 63,
    SquidInk = 64,
    SweepAttack = 65,
    TotemOfUndying = 66,
    Underwater = 67,
    Splash = 68,
    Witch = 69,
    BubblePop = 70,
    CurrentDown = 71,
    BubbleColumnUp = 72,
    Nautilus = 73,
    Dolphin = 74,
    CampfireCosySmoke = 75,
    CampfireSignalSmoke = 76,
    DrippingHoney = 77,
    FallingHoney = 78,
    LandingHoney = 79,
    FallingNectar = 80,
    FallingSporeBlossom = 81,
    Ash = 82,
    CrimsonSpore = 83,
    WarpedSpore = 84,
    SporeBlossomAir = 85,
    DrippingObsidianTear = 86,
    FallingObsidianTear = 87,
    LandingObsidianTear = 88,
    ReversePortal = 89,
    WhiteAsh = 90,
    SmallFlame = 91,
    Snowflake = 92,
    DrippingDripstoneLava = 93,
    FallingDripstoneLava = 94,
    DrippingDripstoneWater = 95,
    FallingDripstoneWater = 96,
    GlowSquidInk = 97,
    Glow = 98,
    WaxOn = 99,
    WaxOff = 100,
    ElectricSpark = 101,
    Scrape = 102,
    Shriek = 103,
    EggCrack = 104,
    DustPlume = 105,
    TrialSpawnerDetectionOminous = 106,
    VaultConnection = 107,
    DustPillar = 108,
    OminousSpawning = 109,
    RaidOmen = 110,
    TrialOmen = 111,
    BlockCrumble = 112,
}

impl ParticleType {
    /// Convert from raw ID
    pub fn from_id(id: i32) -> Option<Self> {
        // Use a range check since we have sequential IDs
        if (0..=112).contains(&id) {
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
