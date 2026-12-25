//! Level sound event packet
//!
//! Plays a sound event at a position in the world.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/LevelSoundEventPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/LevelSoundEventPacket.java
//!
//! Packet ID: 123 (varies by version, but current is 123)

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::sync::OnceLock;

use super::VersionedPacket;
use crate::types::Vector3f;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 123
///
/// Plays a sound event in the world. This is the main sound packet used
/// for most game sounds in modern protocol versions.
///
/// ## Version History
/// - v332: Base format (sound, position, extraData, identifier, babySound, relativeVolumeDisabled)
/// - v786: Added entityUniqueId field
/// - v975: Added optional fireAtPosition
///
/// Note: LevelSoundEvent1Packet (ID: 24) and LevelSoundEvent2Packet (ID: 120)
/// are older versions used in earlier protocol versions.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/LevelSoundEventPacket.java
#[derive(Debug, Clone, Default)]
pub struct LevelSoundEventPacket {
    /// Sound event ID (see sound_events module for common values)
    pub sound: u32,

    /// Position where the sound plays
    pub position: Vector3f,

    /// Extra data for the sound (e.g., block runtime ID for block sounds)
    pub extra_data: i32,

    /// Entity/block identifier (e.g., "minecraft:stone")
    pub identifier: String,

    /// Whether this is a baby sound variant
    pub baby_sound: bool,

    /// Whether relative volume adjustment is disabled
    pub relative_volume_disabled: bool,

    /// Entity unique ID (v786+)
    pub entity_unique_id: i64,

    /// Optional fire origin appended by v975+.
    pub fire_at_position: Option<Vector3f>,
}

impl VersionedPacket for LevelSoundEventPacket {
    fn packet_id() -> u32 {
        123
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        if version >= 1001 {
            buf.write_string(sound_name_v1001(self.sound)?);
        } else {
            buf.write_unsigned_var_int(self.sound);
        }
        buf.write_float_le(self.position.x);
        buf.write_float_le(self.position.y);
        buf.write_float_le(self.position.z);
        buf.write_var_int(self.extra_data);
        buf.write_string(&self.identifier);
        buf.put_u8(if self.baby_sound { 1 } else { 0 });
        buf.put_u8(if self.relative_volume_disabled { 1 } else { 0 });

        // v786+: entityUniqueId
        if version >= 786 {
            buf.put_i64_le(self.entity_unique_id);
        }

        if version >= 975 {
            buf.write_bool(self.fire_at_position.is_some());
            if let Some(position) = self.fire_at_position {
                buf.write_float_le(position.x);
                buf.write_float_le(position.y);
                buf.write_float_le(position.z);
            }
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let sound = if version >= 1001 {
            sound_id_v1001(&buf.read_string()?)?
        } else {
            buf.read_unsigned_var_int()?
        };
        let x = buf.read_float_le()?;
        let y = buf.read_float_le()?;
        let z = buf.read_float_le()?;
        let position = Vector3f { x, y, z };
        let extra_data = buf.read_var_int()?;
        let identifier = buf.read_string()?;

        if buf.remaining() < 2 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let baby_sound = buf.get_u8() != 0;
        let relative_volume_disabled = buf.get_u8() != 0;

        // v786+: entityUniqueId
        let entity_unique_id = if version >= 786 {
            if buf.remaining() < 8 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.get_i64_le()
        } else {
            0
        };

        let fire_at_position = if version >= 975 && buf.read_bool()? {
            Some(Vector3f {
                x: buf.read_float_le()?,
                y: buf.read_float_le()?,
                z: buf.read_float_le()?,
            })
        } else {
            None
        };

        Ok(Self {
            sound,
            position,
            extra_data,
            identifier,
            baby_sound,
            relative_volume_disabled,
            entity_unique_id,
            fire_at_position,
        })
    }
}

/// What came after version 1001. Only the name is sent since then, so the ids are our own.
const NEW_SOUNDS: [&str; 10] = [
    "mount", "dismount", "straw_bed.break_leave", "ice_ball.break", "convert_to_frostbite",
    "convert_to_zombie", "crack", "ice_ball.throw", "record.flurry", "imitate.frostbite",
];

static SOUND_NAMES_V1001: OnceLock<Vec<Option<String>>> = OnceLock::new();

fn sound_names_v1001() -> &'static [Option<String>] {
    SOUND_NAMES_V1001
        .get_or_init(|| {
            let mut names: Vec<Option<String>> = serde_json::from_str(include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../resources/bedrock/sound_events.26_30.json"
            )))
            .expect("generated v1001 sound event table must be valid JSON");
            names.extend(NEW_SOUNDS.map(|name| Some(name.to_string())));
            names
        })
        .as_slice()
}

fn sound_name_v1001(id: u32) -> Result<&'static str, ProtocolError> {
    sound_names_v1001()
        .get(id as usize)
        .and_then(Option::as_deref)
        .ok_or_else(|| {
            ProtocolError::SerializeError(format!(
                "sound event ID {id} is not registered in Bedrock v1001"
            ))
        })
}

fn sound_id_v1001(name: &str) -> Result<u32, ProtocolError> {
    sound_names_v1001()
        .iter()
        // SoundEvent.fromName builds its map in enum order and later duplicate
        // serialize names replace earlier ones. In v1001 all duplicates are
        // deprecated placeholders named "undefined", followed by UNDEFINED.
        .rposition(|candidate| candidate.as_deref() == Some(name))
        .map(|id| id as u32)
        .ok_or_else(|| {
            ProtocolError::DeserializeError(format!(
                "sound event name {name:?} is not registered in Bedrock v1001"
            ))
        })
}

impl LevelSoundEventPacket {
    /// Create a new level sound event packet
    pub fn new(sound: u32, position: Vector3f) -> Self {
        Self {
            sound,
            position,
            ..Default::default()
        }
    }

    /// Create a sound event at a position
    pub fn at(sound: u32, x: f32, y: f32, z: f32) -> Self {
        Self::new(sound, Vector3f::new(x, y, z))
    }

    /// Set the extra data
    pub fn with_extra_data(mut self, extra_data: i32) -> Self {
        self.extra_data = extra_data;
        self
    }

    /// Set the identifier
    pub fn with_identifier(mut self, identifier: impl Into<String>) -> Self {
        self.identifier = identifier.into();
        self
    }
}

#[cfg(test)]
mod version_tests {
    use super::*;

    #[test]
    fn v975_appends_optional_fire_position() {
        let packet = LevelSoundEventPacket {
            fire_at_position: Some(Vector3f::new(1.25, -2.5, 3.75)),
            ..LevelSoundEventPacket::new(sound_events::FIRE, Vector3f::new(4.0, 5.0, 6.0))
        };

        let mut v944 = BytesMut::new();
        packet.serialize(&mut v944, 944).unwrap();
        let mut v975 = BytesMut::new();
        packet.serialize(&mut v975, 975).unwrap();
        assert_eq!(v975.len(), v944.len() + 13);

        let decoded = LevelSoundEventPacket::deserialize(&mut v975.freeze(), 975).unwrap();
        assert_eq!(decoded.fire_at_position, packet.fire_at_position);
    }

    #[test]
    fn v1001_writes_the_sound_serialize_name() {
        let packet = LevelSoundEventPacket::new(
            sound_events::ABSORB_BLOCK,
            Vector3f::new(1.0, 2.0, 3.0),
        );
        let mut bytes = BytesMut::new();
        packet.serialize(&mut bytes, 1001).unwrap();
        assert_eq!(bytes[0], "absorb_block".len() as u8);
        assert_eq!(&bytes[1..13], b"absorb_block");

        let decoded = LevelSoundEventPacket::deserialize(&mut bytes.freeze(), 1001).unwrap();
        assert_eq!(decoded.sound, sound_events::ABSORB_BLOCK);
    }

    #[test]
    fn the_newer_sounds_have_names() {
        for name in NEW_SOUNDS {
            let packet = LevelSoundEventPacket::new(sound_id_v1001(name).unwrap(), Vector3f::default());
            let mut bytes = BytesMut::new();
            packet.serialize(&mut bytes, 2168).unwrap();
            assert_eq!(bytes[1..=name.len()], *name.as_bytes());
            assert_eq!(LevelSoundEventPacket::deserialize(&mut bytes.freeze(), 2168).unwrap().sound, packet.sound);
        }
    }

    #[test]
    fn v1001_undefined_name_resolves_to_the_current_type_map_entry() {
        let mut bytes = BytesMut::new();
        bytes.write_string("undefined");
        bytes.extend_from_slice(&[0; 12]); // position
        bytes.write_var_int(0); // extra data
        bytes.write_string(""); // identifier
        bytes.put_u8(0); // baby sound
        bytes.put_u8(0); // relative volume disabled
        bytes.put_i64_le(0); // entity unique ID
        bytes.put_u8(0); // no fire position

        let decoded = LevelSoundEventPacket::deserialize(&mut bytes.freeze(), 1001).unwrap();
        assert_eq!(decoded.sound, sound_events::UNDEFINED_V1001);
    }
}

/// Common sound event IDs
///
/// Based on org/cloudburstmc/protocol/bedrock/data/SoundEvent.java
/// Note: These are raw IDs as used in CloudburstMC TypeMap
pub mod sound_events {
    // Item/interaction sounds
    pub const ITEM_USE_ON: u32 = 0;
    pub const HIT: u32 = 1;
    pub const STEP: u32 = 2;
    pub const FLY: u32 = 3;
    pub const JUMP: u32 = 4;
    pub const BREAK: u32 = 5;
    pub const PLACE: u32 = 6;
    pub const HEAVY_STEP: u32 = 7;
    pub const GALLOP: u32 = 8;
    pub const FALL: u32 = 9;
    pub const AMBIENT: u32 = 10;
    pub const AMBIENT_BABY: u32 = 11;
    pub const AMBIENT_IN_WATER: u32 = 12;
    pub const BREATHE: u32 = 13;
    pub const DEATH: u32 = 14;
    pub const DEATH_IN_WATER: u32 = 15;
    pub const DEATH_TO_ZOMBIE: u32 = 16;
    pub const HURT: u32 = 17;
    pub const HURT_IN_WATER: u32 = 18;
    pub const MAD: u32 = 19;
    pub const BOOST: u32 = 20;
    pub const BOW: u32 = 21;
    pub const SQUISH_BIG: u32 = 22;
    pub const SQUISH_SMALL: u32 = 23;
    pub const FALL_BIG: u32 = 24;
    pub const FALL_SMALL: u32 = 25;
    pub const SPLASH: u32 = 26;
    pub const FIZZ: u32 = 27;
    pub const FLAP: u32 = 28;
    pub const SWIM: u32 = 29;
    pub const DRINK: u32 = 30;
    pub const EAT: u32 = 31;
    pub const TAKEOFF: u32 = 32;
    pub const SHAKE: u32 = 33;
    pub const PLOP: u32 = 34;
    pub const LAND: u32 = 35;
    pub const SADDLE: u32 = 36;
    pub const ARMOR: u32 = 37;
    pub const MOB_ARMOR_STAND_PLACE: u32 = 38;
    pub const ADD_CHEST: u32 = 39;
    pub const THROW: u32 = 40;
    pub const ATTACK: u32 = 41;
    pub const ATTACK_NODAMAGE: u32 = 42;
    pub const ATTACK_STRONG: u32 = 43;
    pub const WARN: u32 = 44;
    pub const SHEAR: u32 = 45;
    pub const MILK: u32 = 46;
    pub const THUNDER: u32 = 47;
    pub const EXPLODE: u32 = 48;
    pub const FIRE: u32 = 49;
    pub const IGNITE: u32 = 50;
    pub const FUSE: u32 = 51;
    pub const STARE: u32 = 52;
    pub const SPAWN: u32 = 53;
    pub const SHOOT: u32 = 54;
    pub const BREAK_BLOCK: u32 = 55;
    pub const LAUNCH: u32 = 56;
    pub const BLAST: u32 = 57;
    pub const LARGE_BLAST: u32 = 58;
    pub const TWINKLE: u32 = 59;
    pub const REMEDY: u32 = 60;
    pub const UNFECT: u32 = 61;
    pub const LEVELUP: u32 = 62;
    pub const BOW_HIT: u32 = 63;
    pub const BULLET_HIT: u32 = 64;
    pub const EXTINGUISH_FIRE: u32 = 65;
    pub const ITEM_FIZZ: u32 = 66;
    pub const CHEST_OPEN: u32 = 67;
    pub const CHEST_CLOSED: u32 = 68;
    pub const SHULKERBOX_OPEN: u32 = 69;
    pub const SHULKERBOX_CLOSED: u32 = 70;
    pub const ENDERCHEST_OPEN: u32 = 71;
    pub const ENDERCHEST_CLOSED: u32 = 72;
    pub const POWER_ON: u32 = 73;
    pub const POWER_OFF: u32 = 74;
    pub const ATTACH: u32 = 75;
    pub const DETACH: u32 = 76;
    pub const DENY: u32 = 77;
    pub const TRIPOD: u32 = 78;
    pub const POP: u32 = 79;
    pub const DROP_SLOT: u32 = 80;
    pub const NOTE: u32 = 81;
    pub const THORNS: u32 = 82;
    pub const PISTON_IN: u32 = 83;
    pub const PISTON_OUT: u32 = 84;
    pub const PORTAL: u32 = 85;
    pub const WATER: u32 = 86;
    pub const LAVA_POP: u32 = 87;
    pub const LAVA: u32 = 88;
    pub const BURP: u32 = 89;
    pub const BUCKET_FILL_WATER: u32 = 90;
    pub const BUCKET_FILL_LAVA: u32 = 91;
    pub const BUCKET_EMPTY_WATER: u32 = 92;
    pub const BUCKET_EMPTY_LAVA: u32 = 93;
    // NOTE: DOOR_OPEN/DOOR_CLOSE/TRAPDOOR_OPEN/TRAPDOOR_CLOSE/FENCE_GATE_OPEN/FENCE_GATE_CLOSE
    // are intentionally NOT assigned IDs 94-99 here (as a prior version of this file guessed by
    // extrapolating the sequential 0..93 run above). Verified against
    // `upstream/CloudburstMC/Protocol/bedrock-codec/.../codec/v291/Bedrock_v291.java`: v291's
    // `SOUND_EVENTS` TypeMap has NO entry at all for these six sounds (doors/trapdoors/fence
    // gates used the separate `LevelEvent.SOUND_DOOR_OPEN` mechanism instead - see
    // `level_events::SOUND_DOOR_OPEN` in `level_event.rs`). They were only added as
    // `LevelSoundEvent`s in `.../codec/v560/Bedrock_v560.java`, at IDs 452-457 (grouped with
    // `PRESSURE_PLATE_CLICK_OFF`/`_ON` at 448/449 and `BUTTON_CLICK_OFF`/`_ON` at 450/451, all
    // newly introduced in that same version bump), and are unchanged by any later version file up
    // to and including v924 (this crate's `DEFAULT_BEDROCK_PROTOCOL` target) - see the real
    // constants defined further down.
    pub const INSERT: u32 = 100;
    pub const PICKUP: u32 = 101;
    pub const INSERT_ENCHANTED: u32 = 102;
    pub const PICKUP_ENCHANTED: u32 = 103;

    // Additional sounds from CloudburstMC SoundEvent enum
    pub const GLASS: u32 = 104;
    pub const POTION_BREWED: u32 = 105;
    pub const CAST_SPELL: u32 = 106;
    pub const PREPARE_ATTACK: u32 = 107;
    pub const PREPARE_SUMMON: u32 = 108;
    pub const PREPARE_WOLOLO: u32 = 109;
    pub const FANG: u32 = 110;
    pub const CHARGE: u32 = 111;
    pub const CAMERA_TAKE_PICTURE: u32 = 112;
    pub const LEASHKNOT_PLACE: u32 = 113;
    pub const LEASHKNOT_BREAK: u32 = 114;
    pub const GROWL: u32 = 115;
    pub const WHINE: u32 = 116;
    pub const PANT: u32 = 117;
    pub const PURR: u32 = 118;
    pub const PURREOW: u32 = 119;
    pub const DEATH_MIN_VOLUME: u32 = 120;
    pub const DEATH_MID_VOLUME: u32 = 121;
    pub const IMITATE_BLAZE: u32 = 122;
    pub const IMITATE_CAVE_SPIDER: u32 = 123;
    pub const IMITATE_CREEPER: u32 = 124;
    pub const IMITATE_ELDER_GUARDIAN: u32 = 125;
    pub const IMITATE_ENDER_DRAGON: u32 = 126;
    pub const IMITATE_ENDERMAN: u32 = 127;
    pub const IMITATE_EVOCATION_ILLAGER: u32 = 128;
    pub const IMITATE_GHAST: u32 = 129;
    pub const IMITATE_HUSK: u32 = 130;
    pub const IMITATE_ILLUSION_ILLAGER: u32 = 131;
    pub const IMITATE_MAGMA_CUBE: u32 = 132;
    pub const IMITATE_POLAR_BEAR: u32 = 133;
    pub const IMITATE_SHULKER: u32 = 134;
    pub const IMITATE_SILVERFISH: u32 = 135;
    pub const IMITATE_SKELETON: u32 = 136;
    pub const IMITATE_SLIME: u32 = 137;
    pub const IMITATE_SPIDER: u32 = 138;
    pub const IMITATE_STRAY: u32 = 139;
    pub const IMITATE_VEX: u32 = 140;
    pub const IMITATE_VINDICATION_ILLAGER: u32 = 141;
    pub const IMITATE_WITCH: u32 = 142;
    pub const IMITATE_WITHER: u32 = 143;
    pub const IMITATE_WITHER_SKELETON: u32 = 144;
    pub const IMITATE_WOLF: u32 = 145;
    pub const IMITATE_ZOMBIE: u32 = 146;
    pub const IMITATE_ZOMBIE_PIGMAN: u32 = 147;
    pub const IMITATE_ZOMBIE_VILLAGER: u32 = 148;
    pub const BLOCK_END_PORTAL_FRAME_FILL: u32 = 149;
    pub const BLOCK_END_PORTAL_SPAWN: u32 = 150;
    pub const RANDOM_ANVIL_USE: u32 = 151;
    pub const BOTTLE_DRAGON_BREATH: u32 = 152;
    pub const PORTAL_TRAVEL: u32 = 153;
    pub const ITEM_TRIDENT_HIT: u32 = 154;
    pub const ITEM_TRIDENT_RETURN: u32 = 155;
    pub const ITEM_TRIDENT_RIPTIDE_1: u32 = 156;
    pub const ITEM_TRIDENT_RIPTIDE_2: u32 = 157;
    pub const ITEM_TRIDENT_RIPTIDE_3: u32 = 158;
    pub const ITEM_TRIDENT_THROW: u32 = 159;
    pub const ITEM_TRIDENT_THUNDER: u32 = 160;
    pub const ITEM_TRIDENT_HIT_GROUND: u32 = 161;
    pub const DEFAULT: u32 = 162;
    pub const ELEMCONSTRUCT_OPEN: u32 = 163;
    pub const ICEBOMB_HIT: u32 = 164;
    pub const BALLOONPOP: u32 = 165;
    pub const LT_REACTION_ICEBOMB: u32 = 166;
    pub const LT_REACTION_BLEACH: u32 = 167;
    pub const LT_REACTION_ELEPHANT_TOOTHPASTE: u32 = 168;
    pub const LT_REACTION_ELEPHANT_TOOTHPASTE2: u32 = 169;
    pub const LT_REACTION_GLOW_STICK: u32 = 170;
    pub const LT_REACTION_GLOW_STICK2: u32 = 171;
    pub const LT_REACTION_LUMINOL: u32 = 172;
    pub const LT_REACTION_SALT: u32 = 173;
    pub const LT_REACTION_FERTILIZER: u32 = 174;
    pub const LT_REACTION_FIREBALL: u32 = 175;
    pub const LT_REACTION_MAGNESIUM_SALT: u32 = 176;
    pub const LT_REACTION_MISC_FIRE: u32 = 177;
    pub const LT_REACTION_FIRE: u32 = 178;
    pub const LT_REACTION_MISC_EXPLOSION: u32 = 179;
    pub const LT_REACTION_MISC_MYSTICAL: u32 = 180;
    pub const LT_REACTION_MISC_MYSTICAL2: u32 = 181;
    pub const LT_REACTION_PRODUCT: u32 = 182;
    pub const SPARKLER_USE: u32 = 183;
    pub const GLOWSTICK_USE: u32 = 184;
    pub const SPARKLER_ACTIVE: u32 = 185;
    pub const CONVERT_TO_DROWNED: u32 = 186;
    /// Corrected from a previously-fabricated `187` (this file's `104..` run continues the
    /// "Additional sounds" block as sequential guesses, not verified TypeMap IDs). Verified
    /// against `.../codec/v291/Bedrock_v291.java`'s `SOUND_EVENTS` TypeMap:
    /// `.insert(212, SoundEvent.BUCKET_FILL_FISH)`, unchanged through v924.
    pub const BUCKET_FILL_FISH: u32 = 212;
    /// See `BUCKET_FILL_FISH` above. Verified: `.insert(213, SoundEvent.BUCKET_EMPTY_FISH)`.
    pub const BUCKET_EMPTY_FISH: u32 = 213;
    pub const BUBBLE_UP: u32 = 189;
    pub const BUBBLE_DOWN: u32 = 190;
    pub const BUBBLE_POP: u32 = 191;
    pub const BUBBLE_UP_INSIDE: u32 = 192;
    pub const BUBBLE_DOWN_INSIDE: u32 = 193;
    pub const HURT_BABY: u32 = 194;
    pub const DEATH_BABY: u32 = 195;
    pub const STEP_BABY: u32 = 196;
    pub const SPAWN_BABY: u32 = 197;
    pub const BORN: u32 = 198;
    pub const BLOCK_TURTLE_EGG_BREAK: u32 = 199;
    pub const BLOCK_TURTLE_EGG_CRACK: u32 = 200;
    pub const BLOCK_TURTLE_EGG_HATCH: u32 = 201;
    pub const LAY_EGG: u32 = 202;
    pub const BLOCK_TURTLE_EGG_ATTACK: u32 = 203;
    pub const BEACON_ACTIVATE: u32 = 204;
    pub const BEACON_AMBIENT: u32 = 205;
    pub const BEACON_DEACTIVATE: u32 = 206;
    pub const BEACON_POWER: u32 = 207;
    pub const CONDUIT_ACTIVATE: u32 = 208;
    pub const CONDUIT_AMBIENT: u32 = 209;
    pub const CONDUIT_ATTACK: u32 = 210;
    pub const CONDUIT_DEACTIVATE: u32 = 211;
    pub const CONDUIT_SHORT: u32 = 212;
    pub const SWOOP: u32 = 213;
    pub const BLOCK_BAMBOO_SAPLING_PLACE: u32 = 214;
    pub const PRE_SNEEZE: u32 = 215;
    pub const SNEEZE: u32 = 216;
    pub const AMBIENT_TAME: u32 = 217;
    pub const SCARED: u32 = 218;
    pub const BLOCK_SCAFFOLDING_CLIMB: u32 = 219;
    pub const CROSSBOW_LOADING_START: u32 = 220;
    pub const CROSSBOW_LOADING_MIDDLE: u32 = 221;
    pub const CROSSBOW_LOADING_END: u32 = 222;
    pub const CROSSBOW_SHOOT: u32 = 223;
    pub const CROSSBOW_QUICK_CHARGE_START: u32 = 224;
    pub const CROSSBOW_QUICK_CHARGE_MIDDLE: u32 = 225;
    pub const CROSSBOW_QUICK_CHARGE_END: u32 = 226;
    pub const AMBIENT_AGGRESSIVE: u32 = 227;
    pub const AMBIENT_WORRIED: u32 = 228;
    pub const CANT_BREED: u32 = 229;
    pub const ITEM_SHIELD_BLOCK: u32 = 230;
    pub const ITEM_BOOK_PUT: u32 = 231;
    pub const BLOCK_GRINDSTONE_USE: u32 = 232;
    pub const BLOCK_BELL_HIT: u32 = 233;
    pub const BLOCK_CAMPFIRE_CRACKLE: u32 = 234;
    pub const ROAR: u32 = 235;
    pub const STUN: u32 = 236;
    pub const BLOCK_SWEET_BERRY_BUSH_HURT: u32 = 237;
    pub const BLOCK_SWEET_BERRY_BUSH_PICK: u32 = 238;
    pub const BLOCK_CARTOGRAPHY_TABLE_USE: u32 = 239;
    pub const BLOCK_STONECUTTER_USE: u32 = 240;
    pub const BLOCK_COMPOSTER_EMPTY: u32 = 241;
    pub const BLOCK_COMPOSTER_FILL: u32 = 242;
    pub const BLOCK_COMPOSTER_FILL_LAYER: u32 = 243;
    pub const BLOCK_COMPOSTER_READY: u32 = 244;
    pub const BLOCK_BARREL_OPEN: u32 = 245;
    pub const BLOCK_BARREL_CLOSE: u32 = 246;
    pub const RAID_HORN: u32 = 247;
    pub const BLOCK_LOOM_USE: u32 = 248;
    pub const AMBIENT_IN_RAID: u32 = 249;
    pub const UI_CARTOGRAPHY_TABLE_TAKE_RESULT: u32 = 250;
    pub const UI_STONECUTTER_TAKE_RESULT: u32 = 251;
    pub const UI_LOOM_TAKE_RESULT: u32 = 252;
    pub const BLOCK_SMOKER_SMOKE: u32 = 253;
    pub const BLOCK_BLASTFURNACE_FIRE_CRACKLE: u32 = 254;
    pub const BLOCK_SMITHING_TABLE_USE: u32 = 255;
    pub const SCREECH: u32 = 256;
    pub const SLEEP: u32 = 257;
    pub const BLOCK_FURNACE_LIT: u32 = 258;
    pub const CONVERT_MOOSHROOM: u32 = 259;
    pub const MILK_SUSPICIOUSLY: u32 = 260;
    pub const CELEBRATE: u32 = 261;
    pub const JUMP_PREVENT: u32 = 262;
    pub const AMBIENT_POLLINATE: u32 = 263;
    pub const BLOCK_BEEHIVE_DRIP: u32 = 264;
    pub const BLOCK_BEEHIVE_ENTER: u32 = 265;
    pub const BLOCK_BEEHIVE_EXIT: u32 = 266;
    pub const BLOCK_BEEHIVE_WORK: u32 = 267;
    pub const BLOCK_BEEHIVE_SHEAR: u32 = 268;
    pub const DRINK_HONEY: u32 = 269;
    pub const AMBIENT_CAVE: u32 = 270;
    pub const RETREAT: u32 = 271;
    pub const CONVERTED_TO_ZOMBIFIED: u32 = 272;
    pub const ADMIRE: u32 = 273;
    pub const STEP_LAVA: u32 = 274;
    pub const TEMPT: u32 = 275;
    pub const PANIC: u32 = 276;
    pub const ANGRY: u32 = 277;
    pub const AMBIENT_WARPED_FOREST: u32 = 278;
    pub const AMBIENT_SOUL_SAND_VALLEY: u32 = 279;
    pub const AMBIENT_NETHER_WASTES: u32 = 280;
    pub const AMBIENT_BASALT_DELTAS: u32 = 281;
    pub const AMBIENT_CRIMSON_FOREST: u32 = 282;
    pub const RESPAWN_ANCHOR_CHARGE: u32 = 283;
    pub const RESPAWN_ANCHOR_DEPLETE: u32 = 284;
    pub const RESPAWN_ANCHOR_SET_SPAWN: u32 = 285;
    pub const RESPAWN_ANCHOR_AMBIENT: u32 = 286;
    pub const SOUL_ESCAPE_QUIET: u32 = 287;
    pub const SOUL_ESCAPE_LOUD: u32 = 288;
    pub const RECORD_PIGSTEP: u32 = 289;
    pub const LINK_COMPASS_TO_LODESTONE: u32 = 290;
    pub const USE_SMITHING_TABLE: u32 = 291;
    pub const EQUIP_NETHERITE: u32 = 292;
    pub const AMBIENT_LOOP_WARPED_FOREST: u32 = 293;
    pub const AMBIENT_LOOP_SOUL_SAND_VALLEY: u32 = 294;
    pub const AMBIENT_LOOP_NETHER_WASTES: u32 = 295;
    pub const AMBIENT_LOOP_BASALT_DELTAS: u32 = 296;
    pub const AMBIENT_LOOP_CRIMSON_FOREST: u32 = 297;
    pub const AMBIENT_ADDITION_WARPED_FOREST: u32 = 298;
    pub const AMBIENT_ADDITION_SOUL_SAND_VALLEY: u32 = 299;
    pub const AMBIENT_ADDITION_NETHER_WASTES: u32 = 300;
    pub const AMBIENT_ADDITION_BASALT_DELTAS: u32 = 301;
    pub const AMBIENT_ADDITION_CRIMSON_FOREST: u32 = 302;
    pub const SCULK_SENSOR_POWER_ON: u32 = 303;
    pub const SCULK_SENSOR_POWER_OFF: u32 = 304;
    /// Corrected from a previously-fabricated `305`. Verified against
    /// `.../codec/v428/Bedrock_v428.java`'s `SOUND_EVENTS` TypeMap:
    /// `.insert(330, SoundEvent.BUCKET_FILL_POWDER_SNOW)`, unchanged through v924.
    pub const BUCKET_FILL_POWDER_SNOW: u32 = 330;
    /// See `BUCKET_FILL_POWDER_SNOW` above. Verified:
    /// `.insert(331, SoundEvent.BUCKET_EMPTY_POWDER_SNOW)`.
    pub const BUCKET_EMPTY_POWDER_SNOW: u32 = 331;
    pub const POINTED_DRIPSTONE_CAULDRON_DRIP_WATER: u32 = 307;
    pub const POINTED_DRIPSTONE_CAULDRON_DRIP_LAVA: u32 = 308;
    pub const POINTED_DRIPSTONE_DRIP_WATER: u32 = 309;
    pub const POINTED_DRIPSTONE_DRIP_LAVA: u32 = 310;
    pub const CAVE_VINES_PICK_BERRIES: u32 = 311;
    pub const BIG_DRIPLEAF_TILT_DOWN: u32 = 312;
    pub const BIG_DRIPLEAF_TILT_UP: u32 = 313;
    pub const COPPER_WAX_ON: u32 = 314;
    pub const COPPER_WAX_OFF: u32 = 315;
    pub const SCRAPE: u32 = 316;
    pub const PLAYER_HURT_DROWN: u32 = 317;
    pub const PLAYER_HURT_ON_FIRE: u32 = 318;
    pub const PLAYER_HURT_FREEZE: u32 = 319;
    pub const USE_SPYGLASS: u32 = 320;
    pub const STOP_USING_SPYGLASS: u32 = 321;
    pub const AMETHYST_BLOCK_CHIME: u32 = 322;
    pub const AMBIENT_SCREAMER: u32 = 323;
    pub const HURT_SCREAMER: u32 = 324;
    pub const DEATH_SCREAMER: u32 = 325;
    pub const MILK_SCREAMER: u32 = 326;
    pub const JUMP_TO_BLOCK: u32 = 327;
    pub const PRE_RAM: u32 = 328;
    pub const PRE_RAM_SCREAMER: u32 = 329;
    pub const RAM_IMPACT: u32 = 330;
    pub const RAM_IMPACT_SCREAMER: u32 = 331;
    pub const SQUID_INK_SQUIRT: u32 = 332;
    pub const GLOW_SQUID_INK_SQUIRT: u32 = 333;
    pub const CONVERT_TO_STRAY: u32 = 334;
    pub const BLOCK_CAKE_ADD_CANDLE: u32 = 335;
    pub const BLOCK_CAKE_EXTINGUISH_CANDLE: u32 = 336;
    pub const AMBIENT_CANDLE: u32 = 337;
    pub const BLOCK_CLICK: u32 = 338;
    pub const BLOCK_CLICK_FAIL: u32 = 339;
    pub const SCULK_CATALYST_BLOOM: u32 = 340;
    pub const SCULK_SHRIEKER_SHRIEK: u32 = 341;
    pub const WARDEN_NEARBY_CLOSE: u32 = 342;
    pub const WARDEN_NEARBY_CLOSER: u32 = 343;
    pub const WARDEN_NEARBY_CLOSEST: u32 = 344;
    pub const WARDEN_SLIGHTLY_ANGRY: u32 = 345;
    pub const WARDEN_LISTENING: u32 = 346;
    pub const WARDEN_LISTENING_ANGRY: u32 = 347;
    pub const SONIC_BOOM: u32 = 348;
    pub const SONIC_CHARGE: u32 = 349;
    pub const ITEM_THROWN: u32 = 350;
    pub const RECORD_5: u32 = 351;
    pub const CONVERT_TO_FROG: u32 = 352;
    pub const RECORD_PLAYING: u32 = 353;
    pub const DRINK_MILK: u32 = 354;
    pub const RECORD_OTHERSIDE: u32 = 355;
    pub const TONGUE: u32 = 356;
    pub const CRACK_IRON_GOLEM: u32 = 357;
    pub const REPAIR_IRON_GOLEM: u32 = 358;
    pub const LISTENING: u32 = 359;
    pub const HEARTBEAT: u32 = 360;
    pub const HORN_BREAK: u32 = 361;
    pub const SCULK_SPREAD: u32 = 362;
    pub const SCULK_CHARGE: u32 = 363;
    pub const SCULK_SENSOR_PLACE: u32 = 364;
    pub const SCULK_SHRIEKER_PLACE: u32 = 365;
    pub const GOAT_CALL_0: u32 = 366;
    pub const GOAT_CALL_1: u32 = 367;
    pub const GOAT_CALL_2: u32 = 368;
    pub const GOAT_CALL_3: u32 = 369;
    pub const GOAT_CALL_4: u32 = 370;
    pub const GOAT_CALL_5: u32 = 371;
    pub const GOAT_CALL_6: u32 = 372;
    pub const GOAT_CALL_7: u32 = 373;
    pub const IMITATE_WARDEN: u32 = 374;
    pub const STOP_RECORD: u32 = 375;
    pub const BRUSH_COMPLETED: u32 = 376;

    // v898 additions
    // Note: The following IDs are based on v898 TypeMap.
    // Sound event IDs can vary between protocol versions due to TypeMap changes.
    /// @since v898
    pub const LUNGE_1: u32 = 566;
    /// @since v898
    pub const LUNGE_2: u32 = 567;
    /// @since v898
    pub const LUNGE_3: u32 = 568;
    /// @since v898
    pub const ATTACK_CRITICAL: u32 = 569;
    /// @since v898
    pub const SPEAR_ATTACK_HIT: u32 = 570;
    /// @since v898
    pub const SPEAR_ATTACK_MISS: u32 = 571;
    /// @since v898
    pub const WOODEN_SPEAR_ATTACK_HIT: u32 = 572;
    /// @since v898
    pub const WOODEN_SPEAR_ATTACK_MISS: u32 = 573;
    /// @since v898
    pub const SPEAR_USE: u32 = 574;
    /// @since v898
    pub const WOODEN_SPEAR_USE: u32 = 575;
    /// @since v898
    pub const IMITATE_PARCHED: u32 = 576;
    /// @since v898
    pub const IMITATE_CAMEL_HUSK: u32 = 577;
    /// @since v924 (replaces UNDEFINED at 578 in v924 TypeMap)
    pub const SADDLE_IN_WATER: u32 = 578;
    /// @since v924
    pub const STONE_SPEAR_ATTACK_HIT: u32 = 579;
    /// @since v924
    pub const IRON_SPEAR_ATTACK_HIT: u32 = 580;
    /// @since v924
    pub const COPPER_SPEAR_ATTACK_HIT: u32 = 581;
    /// @since v924
    pub const GOLDEN_SPEAR_ATTACK_HIT: u32 = 582;
    /// @since v924
    pub const DIAMOND_SPEAR_ATTACK_HIT: u32 = 583;
    /// @since v924
    pub const NETHERITE_SPEAR_ATTACK_HIT: u32 = 584;
    /// @since v924
    pub const STONE_SPEAR_ATTACK_MISS: u32 = 585;
    /// @since v924
    pub const IRON_SPEAR_ATTACK_MISS: u32 = 586;
    /// @since v924
    pub const COPPER_SPEAR_ATTACK_MISS: u32 = 587;
    /// @since v924
    pub const GOLDEN_SPEAR_ATTACK_MISS: u32 = 588;
    /// @since v924
    pub const DIAMOND_SPEAR_ATTACK_MISS: u32 = 589;
    /// @since v924
    pub const NETHERITE_SPEAR_ATTACK_MISS: u32 = 590;
    /// @since v924
    pub const STONE_SPEAR_USE: u32 = 591;
    /// @since v924
    pub const IRON_SPEAR_USE: u32 = 592;
    /// @since v924
    pub const COPPER_SPEAR_USE: u32 = 593;
    /// @since v924
    pub const GOLDEN_SPEAR_USE: u32 = 594;
    /// @since v924
    pub const DIAMOND_SPEAR_USE: u32 = 595;
    /// @since v924
    pub const NETHERITE_SPEAR_USE: u32 = 596;
    /// @since v975
    pub const PUSHED_BY_PLAYER: u32 = 599;
    /// @since v975
    pub const BOUNCE: u32 = 600;
    /// @since v1001
    pub const SLIME_LANDING: u32 = 601;
    /// Sulfur Cube absorbing an item into its "body" slot (26.2 "Chaos Cubed" diamond).
    ///
    /// Verified directly against `upstream/CloudburstMC/Protocol`'s
    /// `codec/v1001/Bedrock_v1001.java` (`.insert(602, SoundEvent.ABSORB_BLOCK)`) - `SoundEvent`
    /// TypeMap IDs are per-version registration order, not Java enum declaration order. v1001
    /// serializes the corresponding `"absorb_block"` name on the wire.
    pub const ABSORB_BLOCK: u32 = 602;
    /// Sulfur Cube ejecting/spitting the item back out. See `ABSORB_BLOCK` docs above - same
    /// v1001-only caveat applies.
    pub const EJECT_BLOCK: u32 = 603;
    /// Undefined/unknown sound event in the v924/v944 TypeMap.
    pub const UNDEFINED: u32 = 597;

    /// Undefined/unknown sound event in the v975 TypeMap.
    pub const UNDEFINED_V975: u32 = 601;

    /// Undefined/unknown sound event in the v1001 TypeMap. Superseded at v2168, which
    /// replaces this ID's meaning with [`MOUNT`] and shifts UNDEFINED to
    /// [`UNDEFINED_V2168`].
    pub const UNDEFINED_V1001: u32 = 611;

    /// Mounting a rideable entity (v2168+; `Bedrock_v2168.SOUND_EVENTS.replace(611,
    /// SoundEvent.MOUNT)` - reuses the v1001 UNDEFINED slot's ID for a new meaning). Not
    /// currently constructed by Geyser's own sound-event translators.
    pub const MOUNT: u32 = 611;
    /// Dismounting a rideable entity (v2168+; `Bedrock_v2168.SOUND_EVENTS.insert(612,
    /// SoundEvent.DISMOUNT)`). Not currently constructed by Geyser's own sound-event
    /// translators.
    pub const DISMOUNT: u32 = 612;
    /// A straw bed breaking/leaving sound (v2168+; `Bedrock_v2168.SOUND_EVENTS.insert(613,
    /// SoundEvent.STRAW_BED_BREAK_LEAVE)`). Not currently constructed by Geyser's own
    /// sound-event translators.
    pub const STRAW_BED_BREAK_LEAVE: u32 = 613;
    /// Undefined/unknown sound event in the v2168 TypeMap (v1001's UNDEFINED ID, 611, was
    /// reassigned to [`MOUNT`] above; this is its replacement).
    pub const UNDEFINED_V2168: u32 = 614;

    // Legacy UNDEFINED ID for v898 (before v924 shifted it)
    pub const UNDEFINED_V898: u32 = 578;

    // Door/trapdoor/fence gate/button interaction sounds.
    //
    // Verified against `upstream/CloudburstMC/Protocol/bedrock-codec/.../codec/v560/Bedrock_v560.java`'s
    // `SOUND_EVENTS` TypeMap (these six sounds - plus PRESSURE_PLATE_CLICK_OFF/_ON, not needed
    // here - were introduced together in that version, extending v557's table) and confirmed
    // unchanged by every later version file up to and including v924 (this crate's
    // `DEFAULT_BEDROCK_PROTOCOL`). Do NOT assume these continue the sequential 0..93 run near the
    // top of this module - v291 has no `LevelSoundEvent` entry for any of them at all (doors used
    // `LevelEvent.SOUND_DOOR_OPEN` instead, see `level_events::SOUND_DOOR_OPEN`); that sequential
    // numbering was a prior guess that this comment corrects.
    pub const PRESSURE_PLATE_CLICK_OFF: u32 = 448;
    pub const PRESSURE_PLATE_CLICK_ON: u32 = 449;
    pub const BUTTON_CLICK_OFF: u32 = 450;
    pub const BUTTON_CLICK_ON: u32 = 451;
    pub const DOOR_OPEN: u32 = 452;
    pub const DOOR_CLOSE: u32 = 453;
    pub const TRAPDOOR_OPEN: u32 = 454;
    pub const TRAPDOOR_CLOSE: u32 = 455;
    pub const FENCE_GATE_OPEN: u32 = 456;
    pub const FENCE_GATE_CLOSE: u32 = 457;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_level_sound_event_roundtrip_v332() {
        let original = LevelSoundEventPacket::at(sound_events::CHEST_OPEN, 100.5, 64.0, -200.25)
            .with_identifier("minecraft:chest");

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 332).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LevelSoundEventPacket::deserialize(&mut read_buf, 332).unwrap();

        assert_eq!(decoded.sound, sound_events::CHEST_OPEN);
        assert_eq!(decoded.position.x, 100.5);
        assert_eq!(decoded.position.y, 64.0);
        assert_eq!(decoded.position.z, -200.25);
        assert_eq!(decoded.identifier, "minecraft:chest");
        assert_eq!(decoded.entity_unique_id, 0); // Not present in v332
    }

    #[test]
    fn test_level_sound_event_roundtrip_v786() {
        let mut original =
            LevelSoundEventPacket::at(sound_events::EXPLODE, 0.0, 64.0, 0.0).with_extra_data(42);
        original.entity_unique_id = 12345;

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 786).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LevelSoundEventPacket::deserialize(&mut read_buf, 786).unwrap();

        assert_eq!(decoded.sound, sound_events::EXPLODE);
        assert_eq!(decoded.extra_data, 42);
        assert_eq!(decoded.entity_unique_id, 12345);
    }

    #[test]
    fn test_level_sound_event_with_baby() {
        let mut original = LevelSoundEventPacket::at(sound_events::AMBIENT, 10.0, 20.0, 30.0);
        original.baby_sound = true;

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 400).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LevelSoundEventPacket::deserialize(&mut read_buf, 400).unwrap();

        assert!(decoded.baby_sound);
    }
}
