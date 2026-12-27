//! The skin of a player, as in the player list and the player skin packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/data/skin/SerializedSkin.java
//! Ported from: org/cloudburstmc/protocol/bedrock/data/skin/PersonaPieceType.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/data/skin/SerializedSkin.java

use bytes::{Buf, BufMut, Bytes, BytesMut};
use uuid::Uuid;

use crate::types::{ProtocolError, ProtocolResult, VarIntRead, VarIntWrite};
use crate::wire::{check_len, limits, need, prelude::*, read_entries, Codec, WireInt};

/// `ImageData`: the largest image of each kind, 4 bytes for a pixel
const MAX_SKIN: usize = 256 * 256 * 4;
const MAX_CAPE: usize = 64 * 32 * 4;
const MAX_ANIMATION: usize = 1024 * 1024 * 4;

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct SerializedSkin {
    pub skin_id: String,
    /// In the player list entry since 2225
    #[until(2225)]
    pub play_fab_id: String,
    /// JSON
    pub skin_resource_patch: String,
    pub skin_width: u32,
    pub skin_height: u32,
    /// RGBA
    #[wire(Image<MAX_SKIN>)]
    pub skin_data: Vec<u8>,
    #[wire(SkinList)]
    pub animations: Vec<AnimationData>,
    pub cape_width: u32,
    pub cape_height: u32,
    /// RGBA
    #[wire(Image<MAX_CAPE>)]
    pub cape_data: Vec<u8>,
    /// JSON
    #[wire(MaxString<{ limits::GEOMETRY_DATA }>)]
    pub geometry_data: String,
    pub geometry_data_engine_version: String,
    /// JSON
    pub animation_data: String,
    pub cape_id: String,
    pub full_skin_id: String,
    /// "wide" or "slim"
    #[wire(ArmSize)]
    pub arm_size: String,
    /// ARGB in hex, like "#0" or "#ff112233"
    #[wire(HexColor)]
    pub skin_color: String,
    #[wire(SkinList)]
    pub persona_pieces: Vec<PersonaPieceData>,
    #[wire(SkinList)]
    pub tint_colors: Vec<PersonaPieceTintData>,
    pub premium: bool,
    pub persona: bool,
    pub cape_on_classic: bool,
    pub primary_user: bool,
    /// `overridingPlayerAppearance`
    pub override_arm_size: bool,
    #[since(2168)]
    #[wire(TrueOrFalse)]
    pub trusted: bool,
    #[since(2168)]
    pub profile_hash: String,
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct AnimationData {
    pub width: u32,
    pub height: u32,
    #[wire(Image<MAX_ANIMATION>)]
    pub data: Vec<u8>,
    #[wire(SkinInt)]
    pub animation_type: AnimatedTextureType,
    pub frames: f32,
    #[wire(SkinInt)]
    pub expression_type: AnimationExpressionType,
}

wire_enum! {
    pub enum AnimatedTextureType {
        None = 0,
        Face = 1,
        Body32x32 = 2,
        Body128x128 = 3,
    }
}

wire_enum! {
    pub enum AnimationExpressionType {
        Linear = 0,
        Blinking = 1,
    }
}

#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct PersonaPieceData {
    pub id: String,
    #[wire(PieceType)]
    pub piece_type: PersonaPieceType,
    #[wire(PackId)]
    pub pack_id: Uuid,
    pub default: bool,
    pub product_id: String,
}

/// Exactly four colors since 2168
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PersonaPieceTintData {
    pub piece_type: PersonaPieceType,
    /// Like [`SerializedSkin::skin_color`]
    pub colors: Vec<String>,
}

macro_rules! persona_piece_types {
    ($($variant:ident = $id:literal $name:literal $long_name:literal,)*) => {
        wire_enum! {
            pub enum PersonaPieceType { $($variant = $id,)* }
        }

        impl PersonaPieceType {
            pub fn name(self) -> &'static str {
                match self { $(Self::$variant => $name,)* }
            }

            #[allow(unreachable_patterns, reason = "one piece has the same name twice")]
            pub fn from_name(name: &str) -> Option<Self> {
                match name {
                    $($name => Some(Self::$variant),)*
                    $($long_name => Some(Self::$variant),)*
                    _ => None,
                }
            }
        }
    };
}
persona_piece_types! {
    Unknown = 0 "unknown" "persona_unknown",
    Skeleton = 1 "skeleton" "persona_skeleton",
    Body = 2 "body" "persona_body",
    Skin = 3 "skin" "persona_skin",
    Bottom = 4 "bottom" "persona_bottom",
    Feet = 5 "feet" "persona_feet",
    Dress = 6 "dress" "persona_dress",
    Top = 7 "top" "persona_top",
    HighPants = 8 "high_pants" "persona_high_pants",
    Hands = 9 "hands" "persona_hand",
    Outerwear = 10 "outerwear" "persona_outerwear",
    FacialHair = 11 "facialhair" "persona_facial_hair",
    Mouth = 12 "mouth" "persona_mouth",
    Eyes = 13 "eyes" "persona_eyes",
    Hair = 14 "hair" "persona_hair",
    Hood = 15 "hood" "persona_hood",
    Back = 16 "back" "persona_back",
    FaceAccessory = 17 "faceaccessory" "persona_face_accessory",
    Head = 18 "head" "persona_head",
    Legs = 19 "legs" "persona_legs",
    LeftLeg = 20 "leftleg" "persona_left_leg",
    RightLeg = 21 "rightleg" "persona_right_leg",
    Arms = 22 "arms" "persona_arms",
    LeftArm = 23 "leftarm" "persona_left_arm",
    RightArm = 24 "rightarm" "persona_right_arm",
    Capes = 25 "capes" "persona_capes",
    ClassicSkin = 26 "classicskin" "persona_classic_skin",
    Emote = 27 "emote" "persona_emote",
    Coco = 28 "coco" "persona_coco",
    Unsupported = 29 "unsupported" "unsupported",
}

/// The pixels of an image, `MAX` bytes at most
struct Image<const MAX: usize>;
impl<const MAX: usize> Codec<Vec<u8>> for Image<MAX> {
    fn write(value: &Vec<u8>, buf: &mut BytesMut, _: i32) -> ProtocolResult<()> {
        buf.write_byte_array(value);
        Ok(())
    }
    fn read(buf: &mut Bytes, _: i32) -> ProtocolResult<Vec<u8>> {
        buf.read_byte_array_max(MAX)
    }
}

/// Numbers in a skin are varints since 2168.
struct SkinInt;
impl<T: WireInt> Codec<T> for SkinInt {
    fn write(value: &T, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        let value = value.to_wire() as u32;
        if version >= 2168 {
            buf.write_unsigned_var_int(value);
        } else {
            buf.put_u32_le(value);
        }
        Ok(())
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<T> {
        let value = if version >= 2168 { buf.read_unsigned_var_int()? } else { u32::read(buf, version)? };
        T::from_wire(value as i64)
    }
}

struct SkinList;
impl<T: Wire> Codec<Vec<T>> for SkinList {
    fn write(value: &Vec<T>, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        SkinInt::write(&(value.len() as u32), buf, version)?;
        value.iter().try_for_each(|entry| entry.write(buf, version))
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Vec<T>> {
        let len: u32 = SkinInt::read(buf, version)?;
        let len = check_len(len as usize, limits::LIST)?;
        read_entries(buf, len, |buf| T::read(buf, version))
    }
}

struct ArmSize;
impl Codec<String> for ArmSize {
    fn write(value: &String, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if version < 2168 {
            return value.write(buf, version);
        }
        buf.write_bool(!value.eq_ignore_ascii_case("slim"));
        Ok(())
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<String> {
        if version < 2168 {
            return String::read(buf, version);
        }
        Ok(if u8::read(buf, version)? == 1 { "wide" } else { "slim" }.to_string())
    }
}

struct HexColor;
impl Codec<String> for HexColor {
    fn write(value: &String, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if version < 2168 {
            return value.write(buf, version);
        }
        let hex = value.strip_prefix('#').unwrap_or(value);
        let argb =
            if hex.is_empty() { 0 } else { u32::from_str_radix(hex, 16).map_err(|_| invalid("color", value))? };
        argb.write(buf, version)
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<String> {
        if version < 2168 {
            return String::read(buf, version);
        }
        Ok(format!("#{:x}", u32::read(buf, version)?))
    }
}

struct TrueOrFalse;
impl Codec<bool> for TrueOrFalse {
    fn write(value: &bool, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        value.to_string().write(buf, version)
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<bool> {
        Ok(String::read(buf, version)?.eq_ignore_ascii_case("true"))
    }
}

struct PieceType;
impl Codec<PersonaPieceType> for PieceType {
    fn write(value: &PersonaPieceType, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if version >= 2168 {
            (*value as u32).write(buf, version)
        } else {
            write_piece_name(*value, buf)
        }
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<PersonaPieceType> {
        if version >= 2168 {
            PersonaPieceType::from_wire(u32::read(buf, version)? as i64)
        } else {
            read_piece_name(buf)
        }
    }
}

fn write_piece_name(piece_type: PersonaPieceType, buf: &mut BytesMut) -> ProtocolResult<()> {
    buf.write_string(piece_type.name());
    Ok(())
}

fn read_piece_name(buf: &mut Bytes) -> ProtocolResult<PersonaPieceType> {
    let name = buf.read_string()?;
    PersonaPieceType::from_name(&name).ok_or_else(|| invalid("persona piece type", &name))
}

struct PackId;
impl Codec<Uuid> for PackId {
    fn write(value: &Uuid, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if version >= 2168 {
            value.write(buf, version)
        } else {
            value.to_string().write(buf, version)
        }
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Uuid> {
        if version >= 2168 {
            return Uuid::read(buf, version);
        }
        let id = buf.read_string()?;
        Uuid::parse_str(&id).map_err(|_| invalid("pack id", &id))
    }
}

impl Wire for PersonaPieceTintData {
    fn write(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        write_piece_name(self.piece_type, buf)?;
        if version < 2168 {
            buf.put_u32_le(self.colors.len() as u32);
        } else if self.colors.len() != 4 {
            return Err(ProtocolError::SerializeError(format!("a tint has 4 colors, not {}", self.colors.len())));
        }
        self.colors.iter().try_for_each(|color| HexColor::write(color, buf, version))
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let piece_type = read_piece_name(buf)?;
        let len = if version >= 2168 {
            4
        } else {
            need(buf, 4)?;
            check_len(buf.get_u32_le() as usize, limits::LIST)?
        };
        Ok(Self { piece_type, colors: read_entries(buf, len, |buf| HexColor::read(buf, version))? })
    }
}

fn invalid(what: &str, value: &str) -> ProtocolError {
    ProtocolError::DeserializeError(format!("invalid {what}: {value:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skin() -> SerializedSkin {
        SerializedSkin {
            skin_id: "s".into(),
            arm_size: "slim".into(),
            skin_color: "#11223344".into(),
            animations: vec![AnimationData {
                frames: 1.0,
                expression_type: AnimationExpressionType::Blinking,
                ..Default::default()
            }],
            persona_pieces: vec![PersonaPieceData {
                id: "p".into(),
                piece_type: PersonaPieceType::Unsupported,
                pack_id: Uuid::from_u64_pair(1, 2),
                default: true,
                product_id: String::new(),
            }],
            tint_colors: vec![PersonaPieceTintData {
                piece_type: PersonaPieceType::Hair,
                colors: ["#ff010203", "#0", "#1", "#2"].map(String::from).to_vec(),
            }],
            ..Default::default()
        }
    }

    fn bytes(skin: &SerializedSkin, version: i32) -> Vec<u8> {
        let mut buf = BytesMut::new();
        skin.write(&mut buf, version).unwrap();
        assert_eq!(&SerializedSkin::read(&mut buf.clone().freeze(), version).unwrap(), skin);
        buf.to_vec()
    }

    #[test]
    fn numbers_replace_the_strings_since_2168() {
        let mut expected = vec![1, b's', 0, 0];
        expected.extend([0; 9]); // image
        expected.extend([1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x80, 0x3f, 1]); // one animation
        expected.extend([0; 9]); // cape
        expected.extend([0; 5]);
        expected.extend([0, 0x44, 0x33, 0x22, 0x11]); // slim, color
        expected.extend([1, 1, b'p', 29, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 1, 0]);
        expected.extend([1, 4, b'h', b'a', b'i', b'r', 3, 2, 1, 0xff, 0, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0]);
        expected.extend([0; 5]);
        expected.extend(b"\x05false\0");
        assert_eq!(bytes(&skin(), 2169), expected);

        // the player fab id behind the skin id moved out
        expected.remove(2);
        assert_eq!(bytes(&skin(), 2225), expected);
    }

    #[test]
    fn older_versions_write_strings() {
        let old = bytes(&skin(), 1001);
        let pieces =
            b"\x04slim\x09#11223344\x01\0\0\0\x01p\x0bunsupported\x2400000000-0000-0001-0000-000000000002\x01\0";
        assert!(old.windows(pieces.len()).any(|part| part == pieces));
        assert!(old.ends_with(b"\x01\0\0\0\x04hair\x04\0\0\0\x09#ff010203\x02#0\x02#1\x02#2\0\0\0\0\0"));
    }

    #[test]
    fn a_tint_needs_four_colors_since_2168() {
        let mut skin = skin();
        skin.tint_colors[0].colors.pop();
        assert!(skin.write(&mut BytesMut::new(), 2168).is_err());
    }
}
