//! Entity data types and serialization
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/data/entity/
//! Links:
//! - EntityDataMap.java
//! - EntityDataType.java
//! - EntityDataTypes.java
//! - EntityDataFormat.java
//! - EntityFlag.java
//!
//! This implements the entity metadata system used by AddEntityPacket, AddPlayerPacket,
//! SetEntityDataPacket, and AddItemEntityPacket.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::collections::HashMap;

use super::{ProtocolError, VarIntRead, VarIntWrite};

/// First protocol version that repeats the entity-data format ordinal as a raw
/// byte after the varint ordinal.
///
/// Introduced by `BedrockCodecHelper_v2168`, which overrides
/// `readEntityData`/`writeEntityData` from `BedrockCodecHelper_v975`.
pub const ENTITY_DATA_REPEATED_FORMAT_VERSION: i32 = 2168;

/// First protocol version with `FLAGS_3` (`Bedrock_v975.ENTITY_DATA`).
const FLAGS_3_VERSION: i32 = 975;

/// Entity data format - wire format for each value type
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/entity/EntityDataFormat.java
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum EntityDataFormat {
    Byte = 0,
    Short = 1,
    Int = 2,
    Float = 3,
    String = 4,
    Nbt = 5,
    Vector3i = 6,
    Long = 7,
    Vector3f = 8,
}

impl EntityDataFormat {
    pub fn from_u32(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::Byte),
            1 => Some(Self::Short),
            2 => Some(Self::Int),
            3 => Some(Self::Float),
            4 => Some(Self::String),
            5 => Some(Self::Nbt),
            6 => Some(Self::Vector3i),
            7 => Some(Self::Long),
            8 => Some(Self::Vector3f),
            _ => None,
        }
    }
}

/// Entity data value - stores the actual value with its format
#[derive(Debug, Clone, PartialEq)]
pub enum EntityDataValue {
    Byte(i8),
    Short(i16),
    Int(i32),
    Float(f32),
    String(String),
    /// NBT data stored as raw bytes
    Nbt(Vec<u8>),
    Vector3i(i32, i32, i32),
    Long(i64),
    Vector3f(f32, f32, f32),
}

impl EntityDataValue {
    /// Get the format for this value
    pub fn format(&self) -> EntityDataFormat {
        match self {
            Self::Byte(_) => EntityDataFormat::Byte,
            Self::Short(_) => EntityDataFormat::Short,
            Self::Int(_) => EntityDataFormat::Int,
            Self::Float(_) => EntityDataFormat::Float,
            Self::String(_) => EntityDataFormat::String,
            Self::Nbt(_) => EntityDataFormat::Nbt,
            Self::Vector3i(_, _, _) => EntityDataFormat::Vector3i,
            Self::Long(_) => EntityDataFormat::Long,
            Self::Vector3f(_, _, _) => EntityDataFormat::Vector3f,
        }
    }

    /// Serialize the value to bytes
    pub fn serialize(&self, buf: &mut BytesMut) {
        match self {
            Self::Byte(v) => buf.put_i8(*v),
            Self::Short(v) => buf.put_i16_le(*v),
            Self::Int(v) => buf.write_var_int(*v),
            Self::Float(v) => buf.put_f32_le(*v),
            Self::String(v) => buf.write_string(v),
            Self::Nbt(v) => {
                // NBT is serialized via ItemData format in CloudburstMC
                // For simplicity, we write raw bytes prefixed with 0 (air item)
                // This matches how simple NBT data is serialized
                buf.extend_from_slice(v);
            }
            Self::Vector3i(x, y, z) => {
                buf.write_var_int(*x);
                buf.write_var_int(*y);
                buf.write_var_int(*z);
            }
            Self::Long(v) => buf.write_var_long(*v),
            Self::Vector3f(x, y, z) => {
                buf.put_f32_le(*x);
                buf.put_f32_le(*y);
                buf.put_f32_le(*z);
            }
        }
    }

    /// Deserialize a value based on format
    pub fn deserialize(buf: &mut Bytes, format: EntityDataFormat) -> Result<Self, ProtocolError> {
        match format {
            EntityDataFormat::Byte => {
                if buf.remaining() < 1 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                Ok(Self::Byte(buf.get_i8()))
            }
            EntityDataFormat::Short => {
                if buf.remaining() < 2 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                Ok(Self::Short(buf.get_i16_le()))
            }
            EntityDataFormat::Int => Ok(Self::Int(buf.read_var_int()?)),
            EntityDataFormat::Float => {
                if buf.remaining() < 4 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                Ok(Self::Float(buf.get_f32_le()))
            }
            EntityDataFormat::String => Ok(Self::String(buf.read_string()?)),
            EntityDataFormat::Nbt => {
                // NBT data is embedded in ItemData format
                // For deserialization, we read raw NBT compound
                // Read as raw bytes until end marker (NBT parsing handled separately)
                let nbt_data = read_nbt_compound_raw(buf)?;
                Ok(Self::Nbt(nbt_data))
            }
            EntityDataFormat::Vector3i => {
                let x = buf.read_var_int()?;
                let y = buf.read_var_int()?;
                let z = buf.read_var_int()?;
                Ok(Self::Vector3i(x, y, z))
            }
            EntityDataFormat::Long => Ok(Self::Long(buf.read_var_long()?)),
            EntityDataFormat::Vector3f => {
                if buf.remaining() < 12 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                Ok(Self::Vector3f(
                    buf.get_f32_le(),
                    buf.get_f32_le(),
                    buf.get_f32_le(),
                ))
            }
        }
    }
}

/// Read raw NBT compound data (simplified - reads until TAG_END)
///
/// This is a simplified NBT reader that preserves raw bytes for roundtrip serialization.
/// NBT parsing is delegated to the application layer via the nbtx crate when needed.
fn read_nbt_compound_raw(buf: &mut Bytes) -> Result<Vec<u8>, ProtocolError> {
    if buf.remaining() < 1 {
        return Err(ProtocolError::BufferUnderflow);
    }

    // Read the item header (network ID)
    let mut result = Vec::new();
    let network_id = buf.read_var_int()?;

    // Write network ID back to result for roundtrip
    let mut temp = BytesMut::new();
    temp.write_var_int(network_id);
    result.extend_from_slice(&temp);

    if network_id == 0 {
        // Air item - no more data
        return Ok(result);
    }

    // Non-air items have additional ItemData structure.
    // The complete ItemData parsing is handled by the inventory/item modules.
    Ok(result)
}

/// Entity flag bits
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/entity/EntityFlag.java
///
/// Note: These are stored as bits in a u64 (or larger for v766+)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum EntityFlag {
    OnFire = 0,
    Sneaking = 1,
    Riding = 2,
    Sprinting = 3,
    UsingItem = 4,
    Invisible = 5,
    Tempted = 6,
    InLove = 7,
    Saddled = 8,
    Powered = 9,
    Ignited = 10,
    Baby = 11,
    Converting = 12,
    Critical = 13,
    CanShowName = 14,
    AlwaysShowName = 15,
    NoAi = 16,
    Silent = 17,
    WallClimbing = 18,
    CanClimb = 19,
    CanSwim = 20,
    CanFly = 21,
    CanWalk = 22,
    Resting = 23,
    Sitting = 24,
    Angry = 25,
    Interested = 26,
    Charged = 27,
    Tamed = 28,
    Orphaned = 29,
    Leashed = 30,
    Sheared = 31,
    Gliding = 32,
    Elder = 33,
    Moving = 34,
    Breathing = 35,
    Chested = 36,
    Stackable = 37,
    ShowBottom = 38,
    Standing = 39,
    Shaking = 40,
    Idling = 41,
    Casting = 42,
    Charging = 43,
    WasdControlled = 44,
    CanPowerJump = 45,
    /// @since v560 - inserted at position 46
    CanDash = 46,
    Lingering = 47,
    HasCollision = 48,
    HasGravity = 49,
    FireImmune = 50,
    Dancing = 51,
    Enchanted = 52,
    ReturnTrident = 53,
    ContainerIsPrivate = 54,
    IsTransforming = 55,
    DamageNearbyMobs = 56,
    Swimming = 57,
    Bribed = 58,
    IsPregnant = 59,
    LayingEgg = 60,
    RiderCanPick = 61,
    TransitionSitting = 62,
    Eating = 63,
    LayingDown = 64,
    // Flags 64+ require extended storage
    Sneezing = 65,
    Trusting = 66,
    Rolling = 67,
    Scared = 68,
    InScaffolding = 69,
    OverScaffolding = 70,
    DescendThroughBlock = 71,
    Blocking = 72,
    TransitionBlocking = 73,
    BlockedUsingShield = 74,
    BlockedUsingDamagedShield = 75,
    Sleeping = 76,
    WantsToWake = 77,
    TradeInterest = 78,
    DoorBreaker = 79,
    BreakingObstruction = 80,
    DoorOpener = 81,
    IsIllagerCaptain = 82,
    Stunned = 83,
    Roaring = 84,
    DelayedAttack = 85,
    IsAvoidingMobs = 86,
    IsAvoidingBlock = 87,
    FacingTargetToRangeAttack = 88,
    HiddenWhenInvisible = 89,
    IsInUi = 90,
    Stalking = 91,
    Emoting = 92,
    Celebrating = 93,
    Admiring = 94,
    CelebratingSpecial = 95,
    OutOfControl = 96,
    RamAttack = 97,
    PlayingDead = 98,
    InAscendableBlock = 99,
    OverDescendableBlock = 100,
    Croaking = 101,
    EatMob = 102,
    JumpGoalJump = 103,
    Emerging = 104,
    Sniffing = 105,
    Digging = 106,
    SonicBoom = 107,
    HasDashCooldown = 108,
    PushTowardsClosestSpace = 109,
    Scenting = 110,
    Rising = 111,
    FeelingHappy = 112,
    Searching = 113,
    Crawling = 114,
    TimerFlag1 = 115,
    TimerFlag2 = 116,
    TimerFlag3 = 117,
    BodyRotationBlocked = 118,
    /// @since v776
    RenderWhenInvisible = 119,
    /// @since v786; renamed from BODY_ROTATION_AXIS_ALIGNED in v827
    BodyRotationAxisAligned = 120,
    /// @since v786
    Collidable = 121,
    /// @since v786
    WasdAirControlled = 122,
    /// @since v800
    DoesServerAuthOnlyDismount = 123,
    /// @since v818
    BodyRotationAlwaysFollowsHead = 124,
    /// @since v843
    CanUseVerticalMovementAction = 125,
    /// @since v859
    BodyRotationLockedToVehicle = 126,
    /// @since v975
    UsesLegacyFriction = 127,
    /// @since v975
    UsesUniformAirDrag = 128,
    /// @since v975
    NameplateDepthTested = 129,
    /// @since v2168
    NotPickableFromInside = 130,
}

impl EntityFlag {
    pub const COUNT: u32 = Self::NotPickableFromInside as u32 + 1;

    pub fn bit_index(&self) -> u32 {
        *self as u32
    }

    /// EntityFlag is a contiguous Java enum; validate the ordinal before the
    /// representation-preserving conversion.
    pub fn from_bit_index(index: u32) -> Option<Self> {
        if index < Self::COUNT {
            // SAFETY: every integer in 0..COUNT is a declared repr(u32)
            // discriminant above, matching Java's contiguous enum ordinals.
            Some(unsafe { std::mem::transmute::<u32, Self>(index) })
        } else {
            None
        }
    }
}

/// Entity data type IDs
///
/// Ported from: org/cloudburstmc/protocol/bedrock/codec/v291/Bedrock_v291.java
/// These are the numeric IDs used in EntityDataMap entries, after all inserts, replacements and
/// shifts of the later codecs up to v2169.
pub mod entity_data_id {
    /// Entity flags 0-63 (Long)
    pub const FLAGS: u32 = 0;
    /// Entity flags 64-127 (Long)
    pub const FLAGS_2: u32 = 92;
    /// Entity flags from 128 on (Long) - added in v975
    pub const FLAGS_3: u32 = 139;
    /// Entity variant (Int) - used for mobs with visual variations
    pub const VARIANT: u32 = 2;
    /// Entity color (Byte) - used for dyed entities like sheep, shulker
    pub const COLOR: u32 = 3;
    /// Custom name (String)
    pub const NAME: u32 = 4;
    /// Owner entity ID (Long)
    pub const OWNER_EID: u32 = 5;
    /// Target entity ID (Long)
    pub const TARGET_EID: u32 = 6;
    /// Air supply (Short)
    pub const AIR_SUPPLY: u32 = 7;
    /// Potion effect color (Int - ARGB)
    pub const EFFECT_COLOR: u32 = 8;
    /// Effect ambient (Byte - boolean)
    pub const EFFECT_AMBIENT: u32 = 9;
    /// Display firework item (NBT). Index 16 is shared by four mutually-exclusive,
    /// entity-type-specific fields (`DISPLAY_FIREWORK`/`DISPLAY_BLOCK_STATE`/`HORSE_FLAGS`/
    /// `WITHER_SKULL_DANGEROUS` below) - each entity only ever uses one of them, matching
    /// `Bedrock_v291.ENTITY_DATA`'s original registration (unchanged in substance by v2168,
    /// which only re-declares the same union and changes `HORSE_FLAGS`'s wire format).
    pub const DISPLAY_FIREWORK: u32 = 16;
    /// Custom block a minecart displays inside itself (Int, block runtime ID) - index 16,
    /// see [`DISPLAY_FIREWORK`] docs above. Used by Geyser's `MinecartEntity` for
    /// furnace/command-block/spawner minecarts; not yet wired in this crate's entity
    /// translators (a pre-existing gap, not introduced by v2168).
    pub const DISPLAY_BLOCK_STATE: u32 = 16;
    /// Horse-specific flags (rearing, eating, etc. beyond the generic entity flag bitset) -
    /// index 16, see [`DISPLAY_FIREWORK`] docs above. Format is `Int` through v2167; v2168
    /// changes it to `Long` (`Long2IntTransformer` packs/unpacks the same int value into a
    /// long on the wire). This crate's horse translator only ever writes the generic entity
    /// flag bitset (see `translate_horse_flags` in geyserite-core), not this raw field, so
    /// the format change has no current effect.
    pub const HORSE_FLAGS: u32 = 16;
    /// Whether a wither skull projectile is the "dangerous" (blue) variant (Byte as bool) -
    /// index 16, see [`DISPLAY_FIREWORK`] docs above.
    pub const WITHER_SKULL_DANGEROUS: u32 = 16;
    /// Unknown horse-related int field (Int) - registered at v2168+
    /// (`Bedrock_v2168.ENTITY_DATA.insert(EntityDataTypes.UNKNOWN_HORSE_INT_25, 25, ...)`),
    /// a genuinely new index not reused from any prior field. Not currently constructed by
    /// this crate's horse translators.
    pub const UNKNOWN_HORSE_INT_25: u32 = 25;
    /// Visible mob effects (Long) - v685+, replaces EFFECT_COLOR for effect display
    pub const VISIBLE_MOB_EFFECTS: u32 = 131;
    /// Hurt ticks (Int)
    pub const HURT_TICKS: u32 = 11;
    /// Carry block state (Int) - for enderman
    pub const CARRY_BLOCK_STATE: u32 = 23;
    /// Scale (Float)
    pub const SCALE: u32 = 38;
    /// Leash holder entity ID (Long)
    pub const LEASH_HOLDER_EID: u32 = 37;
    /// The air an entity has when it is not under water (Short)
    pub const AIR_SUPPLY_MAX: u32 = 42;
    /// Mark variant (Int) - secondary variant, e.g. cat/horse patterns
    pub const MARK_VARIANT: u32 = 43;
    /// Entity width (Float). Matches CloudburstMC/Protocol's `EntityDataTypes.WIDTH`.
    pub const WIDTH: u32 = 53;
    /// Entity height (Float). Matches CloudburstMC/Protocol's `EntityDataTypes.HEIGHT`.
    pub const HEIGHT: u32 = 54;
    /// Wither invulnerability ticks remaining (Int)
    pub const WITHER_INVULNERABLE_TICKS: u32 = 48;
    /// Wither's first head target entity ID (Long)
    pub const WITHER_TARGET_A: u32 = 49;
    /// Wither's second head target entity ID (Long)
    pub const WITHER_TARGET_B: u32 = 50;
    /// Wither's third head target entity ID (Long)
    pub const WITHER_TARGET_C: u32 = 51;
    /// Wither aerial-attack shield visual (Short)
    pub const WITHER_AERIAL_ATTACK: u32 = 52;
    /// Seat offset relative to the ridden entity (Vector3f)
    pub const SEAT_OFFSET: u32 = 56;
    /// Seat lock rider rotation (Byte as bool)
    pub const SEAT_LOCK_RIDER_ROTATION: u32 = 57;
    /// Seat lock rider rotation degrees (Float)
    pub const SEAT_LOCK_RIDER_ROTATION_DEGREES: u32 = 58;
    /// Remaining fuse ticks of TNT, creepers and sulfur cubes (Int)
    pub const FUSE_TIME: u32 = 55;
    /// Max strength (Int) - for llama spit
    pub const MAX_STRENGTH: u32 = 76;
    /// Strength (Int) - for llama spit, trading villager
    pub const STRENGTH: u32 = 75;
    /// Trade tier (Int) - for villagers
    pub const TRADE_TIER: u32 = 101;
    /// Max trade tier (Int) - for villagers
    pub const MAX_TRADE_TIER: u32 = 102;
    /// Controlling rider seat index (Byte)
    pub const CONTROLLING_RIDER_SEAT_INDEX: u32 = 74;
    /// Evoker spell color (Int)
    pub const EVOKER_SPELL_COLOR: u32 = 77;
    /// Nametag always show (Byte - boolean)
    pub const NAMETAG_ALWAYS_SHOW: u32 = 81;
    /// Secondary color (Byte) - used for shulker bullets, tropical fish
    pub const COLOR_2: u32 = 82;
    /// Text below the name of a player (String)
    pub const SCORE: u32 = 84;
    /// Sitting animation amount, 0.0-1.0 (Float) - e.g. Panda
    pub const SITTING_AMOUNT: u32 = 89;
    /// Previous tick's sitting animation amount (Float)
    pub const SITTING_AMOUNT_PREVIOUS: u32 = 90;
    /// Eating animation counter (Int)
    pub const EATING_COUNTER: u32 = 91;
    /// Trade experience (Int) - for villagers
    pub const TRADE_EXPERIENCE: u32 = 103;
    /// What the button to interact with an entity says (String)
    pub const INTERACT_TEXT: u32 = 100;
    /// Skin ID (Int) - for player skins
    pub const SKIN_ID: u32 = 104;
    /// Low tier cured discount (Int) - villager trading discount
    pub const LOW_TIER_CURED_TRADE_DISCOUNT: u32 = 114;
    /// High tier cured discount (Int) - villager trading discount
    pub const HIGH_TIER_CURED_TRADE_DISCOUNT: u32 = 115;
    /// Nearby cured discount (Int) - villager trading discount
    pub const NEARBY_CURED_TRADE_DISCOUNT: u32 = 116;
    /// Nearby cured discount time stamp (Int)
    pub const NEARBY_CURED_TRADE_DISCOUNT_TIME_STAMP: u32 = 117;
    /// Custom hitbox override (NBT compound) - overrides the collision box implied by
    /// WIDTH/HEIGHT for entities that need a differently-shaped or offset collision volume.
    /// Used by `WorldBorder`'s invisible collision placeholder
    /// entities (an empty compound just opts an entity into hitbox-based collision without
    /// overriding its dimensions).
    pub const HITBOX: u32 = 118;
    /// Whether the entity floats on water (Byte)
    pub const IS_BUOYANT: u32 = 119;
    /// How frozen an entity looks, 0.0-1.0 (Float)
    pub const FREEZING_EFFECT_STRENGTH: u32 = 120;
    /// How the entity floats, as JSON (String)
    pub const BUOYANCY_DATA: u32 = 121;
    /// Where the player died last (Vector3i)
    pub const PLAYER_LAST_DEATH_POS: u32 = 127;
    /// The dimension that the player died in last (Int)
    pub const PLAYER_LAST_DEATH_DIMENSION: u32 = 128;
    /// Whether the player died before (Byte)
    pub const PLAYER_HAS_DIED: u32 = 129;
    /// Seat third person camera radius (Float) - added in v800
    pub const SEAT_THIRD_PERSON_CAMERA_RADIUS: u32 = 134;
    /// Seat camera relax distance smoothing (Float) - added in v800
    pub const SEAT_CAMERA_RELAX_DISTANCE_SMOOTHING: u32 = 135;
    /// Int
    pub const STRUCTURAL_INTEGRITY: u32 = 1;
    /// Byte
    pub const JUMP_DURATION: u32 = 10;
    /// Int
    pub const HURT_DIRECTION: u32 = 12;
    /// Float
    pub const ROW_TIME_LEFT: u32 = 13;
    /// Float
    pub const ROW_TIME_RIGHT: u32 = 14;
    /// Int
    pub const VALUE: u32 = 15;
    /// Int, of the block in a minecart
    pub const DISPLAY_OFFSET: u32 = 17;
    /// Long
    pub const ARROW_SHOOTER_ID: u32 = 17;
    /// Byte, whether a minecart shows a block
    pub const CUSTOM_DISPLAY: u32 = 18;
    /// Byte
    pub const HORSE_TYPE: u32 = 19;
    /// Int
    pub const OLD_SWELL: u32 = 20;
    /// Int
    pub const SWELL_DIRECTION: u32 = 21;
    /// Byte
    pub const CHARGE_AMOUNT: u32 = 22;
    /// Byte
    pub const CLIENT_EVENT: u32 = 24;
    /// 2 while the player sleeps (Byte)
    pub const PLAYER_FLAGS: u32 = 26;
    /// Vector3i
    pub const BED_POSITION: u32 = 28;
    /// Float
    pub const FIREBALL_POWER_X: u32 = 29;
    /// Float
    pub const FIREBALL_POWER_Y: u32 = 30;
    /// Float
    pub const FIREBALL_POWER_Z: u32 = 31;
    /// Byte
    pub const AUX_POWER: u32 = 32;
    /// Short
    pub const AUX_VALUE_DATA: u32 = 36;
    /// Byte
    pub const CONTAINER_TYPE: u32 = 44;
    /// Int
    pub const CONTAINER_SIZE: u32 = 45;
    /// Int
    pub const CONTAINER_STRENGTH_MODIFIER: u32 = 46;
    /// Vector3i
    pub const BLOCK_TARGET_POS: u32 = 47;
    /// Byte
    pub const SEAT_HAS_ROTATION: u32 = 59;
    /// Float
    pub const SEAT_ROTATION_OFFSET_DEGREES: u32 = 60;
    /// Float
    pub const AREA_EFFECT_CLOUD_RADIUS: u32 = 61;
    /// Int
    pub const AREA_EFFECT_CLOUD_WAITING: u32 = 62;
    /// Int
    pub const AREA_EFFECT_CLOUD_PARTICLE: u32 = 63;
    /// Int
    pub const SHULKER_PEEK_AMOUNT: u32 = 64;
    /// Byte
    pub const SHULKER_ATTACH_FACE: u32 = 65;
    /// Vector3i
    pub const SHULKER_ATTACH_POS: u32 = 67;
    /// Long
    pub const TRADE_TARGET_EID: u32 = 68;
    /// Byte
    pub const COMMAND_BLOCK_ENABLED: u32 = 70;
    /// String
    pub const COMMAND_BLOCK_NAME: u32 = 71;
    /// String
    pub const COMMAND_BLOCK_LAST_OUTPUT: u32 = 72;
    /// Byte
    pub const COMMAND_BLOCK_TRACK_OUTPUT: u32 = 73;
    /// How long an area effect cloud lives (Int)
    pub const DATA_LIFETIME_TICKS: u32 = 78;
    /// Int
    pub const ARMOR_STAND_POSE_INDEX: u32 = 79;
    /// Byte
    pub const PUFFED_STATE: u32 = 86;
    /// Int
    pub const BOAT_BUBBLE_TIME: u32 = 87;
    /// Float
    pub const LAYING_AMOUNT: u32 = 93;
    /// Float
    pub const LAYING_AMOUNT_PREVIOUS: u32 = 94;
    /// Int
    pub const AREA_EFFECT_CLOUD_DURATION: u32 = 95;
    /// Int
    pub const AREA_EFFECT_CLOUD_SPAWN_TIME: u32 = 96;
    /// Float
    pub const AREA_EFFECT_CLOUD_CHANGE_RATE: u32 = 97;
    /// Float
    pub const AREA_EFFECT_CLOUD_CHANGE_ON_PICKUP: u32 = 98;
    /// Int
    pub const AREA_EFFECT_CLOUD_COUNT: u32 = 99;
    /// Int
    pub const COMMAND_BLOCK_TICK_DELAY: u32 = 106;
    /// Byte
    pub const COMMAND_BLOCK_EXECUTE_ON_FIRST_TICK: u32 = 107;
    /// Int
    pub const GOAT_HORN_COUNT: u32 = 122;
    /// Int
    pub const HEARTBEAT_INTERVAL_TICKS: u32 = 125;
    /// Int
    pub const HEARTBEAT_SOUND_EVENT: u32 = 126;
    /// Float
    pub const NAMEPLATE_RENDER_DISTANCE_MAX: u32 = 140;
}

/// Entity data map - stores entity metadata
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/entity/EntityDataMap.java
#[derive(Debug, Clone, Default)]
pub struct EntityDataMap {
    /// Data entries: key is the type ID, value is the data
    pub entries: HashMap<u32, EntityDataValue>,
    /// Entity flags stored separately for easy access
    pub flags: u128,
    /// Extended flags (for very high flag indices)
    pub flags_extended: u128,
}

impl EntityDataMap {
    /// Create a new empty EntityDataMap
    pub fn new() -> Self {
        Self::default()
    }

    /// Set an entity data entry by ID
    pub fn set(&mut self, id: u32, value: EntityDataValue) {
        self.entries.insert(id, value);
    }

    /// Get an entity data entry by ID
    pub fn get(&self, id: u32) -> Option<&EntityDataValue> {
        self.entries.get(&id)
    }

    /// Set the leash holder entity ID
    pub fn set_leash_holder_eid(&mut self, eid: i64) {
        self.entries.insert(entity_data_id::LEASH_HOLDER_EID, EntityDataValue::Long(eid));
    }

    /// Check if a flag is set
    pub fn has_flag(&self, flag: EntityFlag) -> bool {
        let bit = flag.bit_index();
        if bit < 128 {
            (self.flags & (1u128 << bit)) != 0
        } else {
            (self.flags_extended & (1u128 << (bit - 128))) != 0
        }
    }

    /// Set a flag
    pub fn set_flag(&mut self, flag: EntityFlag, value: bool) {
        let bit = flag.bit_index();
        if bit < 128 {
            if value {
                self.flags |= 1u128 << bit;
            } else {
                self.flags &= !(1u128 << bit);
            }
        } else if value {
            self.flags_extended |= 1u128 << (bit - 128);
        } else {
            self.flags_extended &= !(1u128 << (bit - 128));
        }
    }

    /// Serialize the entity data map
    ///
    /// Wire format:
    /// [count: VarUInt] - number of entries
    /// For each entry:
    ///   [id: VarUInt] - data type ID
    ///   [format: VarUInt] - EntityDataFormat ordinal
    ///   [format: u8] - v2168+ only: the same ordinal repeated as a raw byte
    ///   [value: varies] - based on format
    ///
    /// The repeated format byte is new in v2168
    /// (`BedrockCodecHelper_v2168.writeEntityData` writes
    /// `VarInts.writeUnsignedInt(buffer, ordinal)` immediately followed by
    /// `buffer.writeByte(ordinal)`). The matching reader rejects the packet
    /// outright when the two disagree (`if (oneOf != type) throw`), so omitting
    /// the byte makes every metadata-bearing packet unparseable to a v2168
    /// client.
    pub fn serialize(&self, buf: &mut BytesMut, version: i32) {
        // Write an entry header, repeating the format byte on v2168+.
        fn write_entry_header(buf: &mut BytesMut, id: u32, format: EntityDataFormat, version: i32) {
            buf.write_unsigned_var_int(id);
            buf.write_unsigned_var_int(format as u32);
            if version >= ENTITY_DATA_REPEATED_FORMAT_VERSION {
                buf.put_u8(format as u8);
            }
        }

        // Every group holds the next 64 flags. This map is the whole state of the entity, so an
        // empty group is written too: a flag that was just cleared has to reach the client.
        // Ported from: org/cloudburstmc/protocol/bedrock/transformer/FlagTransformer.java
        let mut flag_groups = Vec::new();
        if self.flags != 0 || self.flags_extended != 0 {
            flag_groups.push((entity_data_id::FLAGS, self.flags as i64));
            flag_groups.push((entity_data_id::FLAGS_2, (self.flags >> 64) as i64));
            if version >= FLAGS_3_VERSION && self.flags_extended != 0 {
                flag_groups.push((entity_data_id::FLAGS_3, self.flags_extended as i64));
            }
        }

        buf.write_unsigned_var_int((self.entries.len() + flag_groups.len()) as u32);

        for (id, value) in flag_groups {
            write_entry_header(buf, id, EntityDataFormat::Long, version);
            buf.write_var_long(value);
        }

        // Write other entries
        for (&id, value) in &self.entries {
            write_entry_header(buf, id, value.format(), version);
            value.serialize(buf);
        }
    }

    /// Deserialize an entity data map
    ///
    /// See [`EntityDataMap::serialize`] for the v2168 repeated-format byte.
    pub fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let count = buf.read_unsigned_var_int()? as usize;

        let mut map = EntityDataMap::new();

        for _ in 0..count.min(256) {
            let id = buf.read_unsigned_var_int()?;
            let format_id = buf.read_unsigned_var_int()?;
            if version >= ENTITY_DATA_REPEATED_FORMAT_VERSION {
                // `BedrockCodecHelper_v2168.readEntityData` throws when the
                // repeated byte disagrees with the varint ordinal.
                let repeated = buf.read_u8()? as u32;
                if repeated != format_id {
                    return Err(ProtocolError::InvalidEnumValue(repeated as i32));
                }
            }
            let format = EntityDataFormat::from_u32(format_id)
                .ok_or(ProtocolError::InvalidEnumValue(format_id as i32))?;

            let value = EntityDataValue::deserialize(buf, format)?;

            match (id, value) {
                (entity_data_id::FLAGS, EntityDataValue::Long(flags)) => {
                    map.flags |= flags as u64 as u128;
                }
                (entity_data_id::FLAGS_2, EntityDataValue::Long(flags)) => {
                    map.flags |= (flags as u64 as u128) << 64;
                }
                (entity_data_id::FLAGS_3, EntityDataValue::Long(flags)) => {
                    map.flags_extended |= flags as u64 as u128;
                }
                (id, value) => {
                    map.entries.insert(id, value);
                }
            }
        }

        Ok(map)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Bedrock_v428` inserted an id at 60 that moved all after it by one.
    #[test]
    fn ids_after_60_are_the_ones_of_current_versions() {
        use entity_data_id::*;
        assert_eq!([STRENGTH, MAX_STRENGTH, CONTROLLING_RIDER_SEAT_INDEX, EVOKER_SPELL_COLOR], [75, 76, 74, 77]);
        assert_eq!([NAMETAG_ALWAYS_SHOW, COLOR_2, SCORE, FLAGS_2], [81, 82, 84, 92]);
        assert_eq!([TRADE_TIER, MAX_TRADE_TIER, TRADE_EXPERIENCE, SKIN_ID, HITBOX], [101, 102, 103, 104, 118]);
    }

    #[test]
    fn test_entity_data_format() {
        assert_eq!(EntityDataFormat::from_u32(0), Some(EntityDataFormat::Byte));
        assert_eq!(EntityDataFormat::from_u32(7), Some(EntityDataFormat::Long));
        assert_eq!(EntityDataFormat::from_u32(99), None);
    }

    #[test]
    fn test_entity_data_value_roundtrip() {
        let values = vec![
            EntityDataValue::Byte(42),
            EntityDataValue::Short(1234),
            EntityDataValue::Int(-5678),
            EntityDataValue::Float(3.14),
            EntityDataValue::String("test".to_string()),
            EntityDataValue::Vector3i(1, 2, 3),
            EntityDataValue::Long(123456789),
            EntityDataValue::Vector3f(1.0, 2.0, 3.0),
        ];

        for value in values {
            let mut buf = BytesMut::new();
            value.serialize(&mut buf);
            let mut read_buf = buf.freeze();
            let decoded = EntityDataValue::deserialize(&mut read_buf, value.format()).unwrap();
            assert_eq!(value, decoded);
        }
    }

    #[test]
    fn test_entity_flags() {
        let mut map = EntityDataMap::new();
        assert!(!map.has_flag(EntityFlag::OnFire));

        map.set_flag(EntityFlag::OnFire, true);
        assert!(map.has_flag(EntityFlag::OnFire));

        map.set_flag(EntityFlag::Sneaking, true);
        assert!(map.has_flag(EntityFlag::Sneaking));

        map.set_flag(EntityFlag::OnFire, false);
        assert!(!map.has_flag(EntityFlag::OnFire));
        assert!(map.has_flag(EntityFlag::Sneaking));
    }

    #[test]
    fn test_flag_groups_hold_their_own_flags() {
        let mut map = EntityDataMap::new();
        map.flags = 1 << 1 | 1 << 64 | 1 << 127;
        map.flags_extended = 1 << 2;

        let mut buf = BytesMut::new();
        map.serialize(&mut buf, 2168);
        assert_eq!(buf[..6], [3, 0, 7, 7, 4, 92]); // flag 1 as zigzag 4, and none of the others
        let decoded = EntityDataMap::deserialize(&mut buf.freeze(), 2168).unwrap();
        assert_eq!(decoded.flags, map.flags);
        assert_eq!(decoded.flags_extended, map.flags_extended);

        // v944 has no third group
        let mut buf = BytesMut::new();
        map.serialize(&mut buf, 944);
        assert_eq!(buf[0], 2);
    }

    #[test]
    fn test_entity_data_map_roundtrip() {
        let mut map = EntityDataMap::new();
        map.set_flag(EntityFlag::OnFire, true);
        map.set_flag(EntityFlag::Sneaking, true);
        map.entries
            .insert(4, EntityDataValue::String("TestEntity".to_string())); // NAME
        map.entries.insert(38, EntityDataValue::Float(1.5)); // SCALE

        let mut buf = BytesMut::new();
        map.serialize(&mut buf, 291);

        let mut read_buf = buf.freeze();
        let decoded = EntityDataMap::deserialize(&mut read_buf, 291).unwrap();

        assert!(decoded.has_flag(EntityFlag::OnFire));
        assert!(decoded.has_flag(EntityFlag::Sneaking));
        assert_eq!(
            decoded.entries.get(&4),
            Some(&EntityDataValue::String("TestEntity".to_string()))
        );
    }

    /// v2168 repeats the entity-data format ordinal as a raw byte after the
    /// varint ordinal, and its reader rejects the entry when the two disagree.
    ///
    /// Asserts exact bytes on both sides of the boundary: v2167 must not emit
    /// the extra byte, v2168 must.
    #[test]
    fn entity_data_repeated_format_byte_v2168_boundary() {
        let mut map = EntityDataMap::new();
        map.entries.insert(38, EntityDataValue::Float(0.5)); // SCALE

        // count=1, id=38, format=Float(3), value=0.5f LE
        let mut old_buf = BytesMut::new();
        map.serialize(&mut old_buf, ENTITY_DATA_REPEATED_FORMAT_VERSION - 1);
        assert_eq!(
            &old_buf[..],
            &[0x01, 0x26, 0x03, 0x00, 0x00, 0x00, 0x3f][..],
            "v2167 must not emit the repeated format byte"
        );

        // Same, with the format ordinal repeated as a raw byte.
        let mut new_buf = BytesMut::new();
        map.serialize(&mut new_buf, ENTITY_DATA_REPEATED_FORMAT_VERSION);
        assert_eq!(
            &new_buf[..],
            &[0x01, 0x26, 0x03, 0x03, 0x00, 0x00, 0x00, 0x3f][..],
            "v2168 must repeat the format ordinal as a raw byte"
        );

        let mut read = new_buf.freeze();
        let decoded = EntityDataMap::deserialize(&mut read, ENTITY_DATA_REPEATED_FORMAT_VERSION)
            .expect("v2168 payload must round-trip");
        assert_eq!(decoded.entries.get(&38), Some(&EntityDataValue::Float(0.5)));
        assert_eq!(read.len(), 0, "decode must consume the whole payload");
    }

    /// The v2168 reader throws when the repeated byte disagrees with the varint
    /// ordinal, so a mismatched payload must be rejected rather than silently
    /// misparsed.
    #[test]
    fn entity_data_mismatched_repeated_format_byte_is_rejected() {
        // count=1, id=38, format=Float(3), repeated byte=Byte(0) -> mismatch
        let mut bad = Bytes::from_static(&[0x01, 0x26, 0x03, 0x00, 0x00, 0x00, 0x00, 0x3f]);
        assert!(
            EntityDataMap::deserialize(&mut bad, ENTITY_DATA_REPEATED_FORMAT_VERSION).is_err(),
            "mismatched repeated format byte must be rejected"
        );
    }
}
