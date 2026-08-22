//! Player skin packet
//!
//! Updates a player's skin for other clients.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerSkinPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PlayerSkinPacket.java
//!
//! Serializers: v291, v388, v390
//!
//! Packet ID: 93

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;
use uuid::Uuid;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

// ============================================================================
// Supporting Skin Types
// ============================================================================

/// Image data (RGBA pixels)
///
/// Contains width, height, and raw RGBA pixel data for skins, capes, and animations.
#[derive(Debug, Clone, Default)]
pub struct ImageData {
    /// Image width in pixels
    pub width: i32,
    /// Image height in pixels
    pub height: i32,
    /// Raw RGBA pixel data (4 bytes per pixel)
    pub image: Vec<u8>,
}

impl ImageData {
    /// Empty image constant
    pub fn empty() -> Self {
        Self {
            width: 0,
            height: 0,
            image: Vec::new(),
        }
    }

    /// Create image data with dimensions
    pub fn new(width: i32, height: i32, image: Vec<u8>) -> Self {
        Self { width, height, image }
    }

    /// Serialize image data (width, height, byte array)
    pub fn serialize(&self, buf: &mut BytesMut) {
        buf.put_i32_le(self.width);
        buf.put_i32_le(self.height);
        buf.write_byte_array(&self.image);
    }

    /// Deserialize image data
    pub fn deserialize(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        if buf.remaining() < 8 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let width = buf.get_i32_le();
        let height = buf.get_i32_le();
        let image = buf.read_byte_array()?;
        Ok(Self { width, height, image })
    }
}

/// Animation texture type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum AnimatedTextureType {
    #[default]
    None = 0,
    Face = 1,
    Body32x32 = 2,
    Body128x128 = 3,
}

impl AnimatedTextureType {
    pub fn from_ordinal(ordinal: i32) -> Option<Self> {
        match ordinal {
            0 => Some(Self::None),
            1 => Some(Self::Face),
            2 => Some(Self::Body32x32),
            3 => Some(Self::Body128x128),
            _ => None,
        }
    }
}

/// Animation expression type (v419+)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum AnimationExpressionType {
    #[default]
    Linear = 0,
    Blinking = 1,
}

impl AnimationExpressionType {
    pub fn from_ordinal(ordinal: i32) -> Option<Self> {
        match ordinal {
            0 => Some(Self::Linear),
            1 => Some(Self::Blinking),
            _ => None,
        }
    }
}

/// Animation data for persona skins
#[derive(Debug, Clone, Default)]
pub struct AnimationData {
    /// Animation image data
    pub image: ImageData,
    /// Type of texture animation
    pub texture_type: AnimatedTextureType,
    /// Number of frames in the animation
    pub frames: f32,
    /// Expression type (v419+)
    pub expression_type: AnimationExpressionType,
}

impl AnimationData {
    pub fn serialize(&self, buf: &mut BytesMut, version: i32) {
        self.image.serialize(buf);
        buf.put_i32_le(self.texture_type as i32);
        buf.put_f32_le(self.frames);
        // v419+: expression type
        if version >= 419 {
            buf.put_i32_le(self.expression_type as i32);
        }
    }

    pub fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let image = ImageData::deserialize(buf)?;
        if buf.remaining() < 8 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let texture_type = AnimatedTextureType::from_ordinal(buf.get_i32_le())
            .unwrap_or(AnimatedTextureType::None);
        let frames = buf.get_f32_le();

        let expression_type = if version >= 419 {
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            AnimationExpressionType::from_ordinal(buf.get_i32_le())
                .unwrap_or(AnimationExpressionType::Linear)
        } else {
            AnimationExpressionType::Linear
        };

        Ok(Self {
            image,
            texture_type,
            frames,
            expression_type,
        })
    }
}

/// Persona piece data for custom skins
#[derive(Debug, Clone, Default)]
pub struct PersonaPieceData {
    /// Piece ID
    pub id: String,
    /// Piece type
    pub piece_type: String,
    /// Pack ID containing this piece
    pub pack_id: String,
    /// Whether this is a default piece
    pub is_default: bool,
    /// Product ID for marketplace pieces
    pub product_id: String,
}

impl PersonaPieceData {
    pub fn serialize(&self, buf: &mut BytesMut) {
        buf.write_string(&self.id);
        buf.write_string(&self.piece_type);
        buf.write_string(&self.pack_id);
        buf.put_u8(self.is_default as u8);
        buf.write_string(&self.product_id);
    }

    pub fn deserialize(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        let id = buf.read_string()?;
        let piece_type = buf.read_string()?;
        let pack_id = buf.read_string()?;
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let is_default = buf.get_u8() != 0;
        let product_id = buf.read_string()?;
        Ok(Self {
            id,
            piece_type,
            pack_id,
            is_default,
            product_id,
        })
    }
}

/// Persona piece tint data
#[derive(Debug, Clone, Default)]
pub struct PersonaPieceTintData {
    /// Piece type to tint
    pub piece_type: String,
    /// Color values as hex strings
    pub colors: Vec<String>,
}

impl PersonaPieceTintData {
    pub fn serialize(&self, buf: &mut BytesMut) {
        buf.write_string(&self.piece_type);
        buf.put_i32_le(self.colors.len() as i32);
        for color in &self.colors {
            buf.write_string(color);
        }
    }

    pub fn deserialize(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        let piece_type = buf.read_string()?;
        if buf.remaining() < 4 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let color_count = buf.get_i32_le() as usize;
        let mut colors = Vec::with_capacity(color_count);
        for _ in 0..color_count {
            colors.push(buf.read_string()?);
        }
        Ok(Self { piece_type, colors })
    }
}

/// Serialized skin data
///
/// Contains all skin information including textures, animations, and persona data.
///
/// ## Version History
/// - v291: Legacy format (skinId, skinData, capeData, geometryName, geometryData, premium)
/// - v388: Full format with ImageData, animations, more fields
/// - v390: Added armSize, skinColor, personaPieces, tintColors
/// - v428: Added playFabId
/// - v465: Added geometryDataEngineVersion, primaryUser, reordered booleans
/// - v568: Added overridingPlayerAppearance
#[derive(Debug, Clone, Default)]
pub struct SerializedSkin {
    /// Skin identifier
    pub skin_id: String,
    /// PlayFab player ID (v428+)
    pub play_fab_id: String,
    /// Skin resource patch JSON
    pub skin_resource_patch: String,
    /// Skin texture data
    pub skin_data: ImageData,
    /// Animation data list
    pub animations: Vec<AnimationData>,
    /// Cape texture data
    pub cape_data: ImageData,
    /// Geometry JSON data
    pub geometry_data: String,
    /// Geometry data engine version (v465+)
    pub geometry_data_engine_version: String,
    /// Animation JSON data
    pub animation_data: String,
    /// Whether this is a premium (paid) skin
    pub premium: bool,
    /// Whether this is a persona skin
    pub persona: bool,
    /// Whether cape shows on classic skin
    pub cape_on_classic: bool,
    /// Whether this is the primary user (v465+)
    pub primary_user: bool,
    /// Cape identifier
    pub cape_id: String,
    /// Full skin identifier (skin + cape)
    pub full_skin_id: String,
    /// Arm size ("wide" or "slim")
    pub arm_size: String,
    /// Skin color as hex string
    pub skin_color: String,
    /// Persona pieces (v390+)
    pub persona_pieces: Vec<PersonaPieceData>,
    /// Persona tint colors (v390+)
    pub tint_colors: Vec<PersonaPieceTintData>,
    /// Whether overriding player appearance (v568+)
    pub overriding_player_appearance: bool,
}

impl SerializedSkin {
    /// Create a new empty skin
    pub fn new() -> Self {
        Self {
            arm_size: "wide".to_string(),
            skin_color: "#0".to_string(),
            primary_user: true,
            overriding_player_appearance: true,
            ..Default::default()
        }
    }

    /// Serialize for v291 (legacy format)
    pub fn serialize_v291(&self, buf: &mut BytesMut) {
        buf.write_string(&self.skin_id);
        buf.write_byte_array(&self.skin_data.image);
        buf.write_byte_array(&self.cape_data.image);
        // Legacy uses geometryName, we derive it from skin_resource_patch or use empty
        buf.write_string("");
        buf.write_string(&self.geometry_data);
        buf.put_u8(self.premium as u8);
    }

    /// Deserialize from v291 (legacy format)
    pub fn deserialize_v291(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        let skin_id = buf.read_string()?;
        let skin_image = buf.read_byte_array()?;
        let cape_image = buf.read_byte_array()?;
        let _geometry_name = buf.read_string()?;
        let geometry_data = buf.read_string()?;
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let premium = buf.get_u8() != 0;

        // Infer skin dimensions from data length
        let (width, height) = match skin_image.len() {
            8192 => (64, 32),   // Single skin
            16384 => (64, 64),  // Double skin
            32768 => (128, 64), // 128x64
            65536 => (128, 128), // 128x128
            _ => (64, 64),      // Default
        };

        Ok(Self {
            skin_id,
            skin_data: ImageData::new(width, height, skin_image),
            cape_data: ImageData::new(64, 32, cape_image),
            geometry_data,
            premium,
            arm_size: "wide".to_string(),
            skin_color: "#0".to_string(),
            primary_user: true,
            overriding_player_appearance: true,
            ..Default::default()
        })
    }

    /// Serialize skin for v388+ format
    pub fn serialize(&self, buf: &mut BytesMut, version: i32) {
        buf.write_string(&self.skin_id);

        // v428+: playFabId
        if version >= 428 {
            buf.write_string(&self.play_fab_id);
        }

        buf.write_string(&self.skin_resource_patch);
        self.skin_data.serialize(buf);

        // Animations
        buf.put_i32_le(self.animations.len() as i32);
        for anim in &self.animations {
            anim.serialize(buf, version);
        }

        self.cape_data.serialize(buf);
        buf.write_string(&self.geometry_data);

        // v465+: geometryDataEngineVersion before animationData
        if version >= 465 {
            buf.write_string(&self.geometry_data_engine_version);
        }

        buf.write_string(&self.animation_data);

        // v465 reordered: booleans at end, capeId/fullSkinId before persona
        if version >= 465 {
            buf.write_string(&self.cape_id);
            buf.write_string(&self.full_skin_id);
            buf.write_string(&self.arm_size);
            buf.write_string(&self.skin_color);

            // Persona pieces
            buf.put_i32_le(self.persona_pieces.len() as i32);
            for piece in &self.persona_pieces {
                piece.serialize(buf);
            }

            // Tint colors
            buf.put_i32_le(self.tint_colors.len() as i32);
            for tint in &self.tint_colors {
                tint.serialize(buf);
            }

            // Booleans at end
            buf.put_u8(self.premium as u8);
            buf.put_u8(self.persona as u8);
            buf.put_u8(self.cape_on_classic as u8);
            buf.put_u8(self.primary_user as u8);

            // v568+: overridingPlayerAppearance
            if version >= 568 {
                buf.put_u8(self.overriding_player_appearance as u8);
            }
        } else {
            // v388-v428: booleans first, then capeId/fullSkinId
            buf.put_u8(self.premium as u8);
            buf.put_u8(self.persona as u8);
            buf.put_u8(self.cape_on_classic as u8);
            buf.write_string(&self.cape_id);
            buf.write_string(&self.full_skin_id);

            // v390+: armSize, skinColor, persona pieces, tint colors
            if version >= 390 {
                buf.write_string(&self.arm_size);
                buf.write_string(&self.skin_color);

                buf.put_i32_le(self.persona_pieces.len() as i32);
                for piece in &self.persona_pieces {
                    piece.serialize(buf);
                }

                buf.put_i32_le(self.tint_colors.len() as i32);
                for tint in &self.tint_colors {
                    tint.serialize(buf);
                }
            }
        }
    }

    /// Deserialize skin from v388+ format
    pub fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let skin_id = buf.read_string()?;

        let play_fab_id = if version >= 428 {
            buf.read_string()?
        } else {
            String::new()
        };

        let skin_resource_patch = buf.read_string()?;
        let skin_data = ImageData::deserialize(buf)?;

        // Animations
        if buf.remaining() < 4 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let anim_count = buf.get_i32_le() as usize;
        let mut animations = Vec::with_capacity(anim_count);
        for _ in 0..anim_count {
            animations.push(AnimationData::deserialize(buf, version)?);
        }

        let cape_data = ImageData::deserialize(buf)?;
        let geometry_data = buf.read_string()?;

        let geometry_data_engine_version = if version >= 465 {
            buf.read_string()?
        } else {
            String::new()
        };

        let animation_data = buf.read_string()?;

        let (premium, persona, cape_on_classic, primary_user, cape_id, full_skin_id,
             arm_size, skin_color, persona_pieces, tint_colors, overriding_player_appearance) =
        if version >= 465 {
            let cape_id = buf.read_string()?;
            let full_skin_id = buf.read_string()?;
            let arm_size = buf.read_string()?;
            let skin_color = buf.read_string()?;

            // Persona pieces
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let piece_count = buf.get_i32_le() as usize;
            let mut persona_pieces = Vec::with_capacity(piece_count);
            for _ in 0..piece_count {
                persona_pieces.push(PersonaPieceData::deserialize(buf)?);
            }

            // Tint colors
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let tint_count = buf.get_i32_le() as usize;
            let mut tint_colors = Vec::with_capacity(tint_count);
            for _ in 0..tint_count {
                tint_colors.push(PersonaPieceTintData::deserialize(buf)?);
            }

            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let premium = buf.get_u8() != 0;
            let persona = buf.get_u8() != 0;
            let cape_on_classic = buf.get_u8() != 0;
            let primary_user = buf.get_u8() != 0;

            let overriding_player_appearance = if version >= 568 {
                if buf.remaining() < 1 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                buf.get_u8() != 0
            } else {
                true
            };

            (premium, persona, cape_on_classic, primary_user, cape_id, full_skin_id,
             arm_size, skin_color, persona_pieces, tint_colors, overriding_player_appearance)
        } else {
            if buf.remaining() < 3 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let premium = buf.get_u8() != 0;
            let persona = buf.get_u8() != 0;
            let cape_on_classic = buf.get_u8() != 0;
            let cape_id = buf.read_string()?;
            let full_skin_id = buf.read_string()?;

            let (arm_size, skin_color, persona_pieces, tint_colors) = if version >= 390 {
                let arm_size = buf.read_string()?;
                let skin_color = buf.read_string()?;

                if buf.remaining() < 4 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                let piece_count = buf.get_i32_le() as usize;
                let mut persona_pieces = Vec::with_capacity(piece_count);
                for _ in 0..piece_count {
                    persona_pieces.push(PersonaPieceData::deserialize(buf)?);
                }

                if buf.remaining() < 4 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                let tint_count = buf.get_i32_le() as usize;
                let mut tint_colors = Vec::with_capacity(tint_count);
                for _ in 0..tint_count {
                    tint_colors.push(PersonaPieceTintData::deserialize(buf)?);
                }

                (arm_size, skin_color, persona_pieces, tint_colors)
            } else {
                ("wide".to_string(), "#0".to_string(), Vec::new(), Vec::new())
            };

            (premium, persona, cape_on_classic, true, cape_id, full_skin_id,
             arm_size, skin_color, persona_pieces, tint_colors, true)
        };

        Ok(Self {
            skin_id,
            play_fab_id,
            skin_resource_patch,
            skin_data,
            animations,
            cape_data,
            geometry_data,
            geometry_data_engine_version,
            animation_data,
            premium,
            persona,
            cape_on_classic,
            primary_user,
            cape_id,
            full_skin_id,
            arm_size,
            skin_color,
            persona_pieces,
            tint_colors,
            overriding_player_appearance,
        })
    }
}

// ============================================================================
// PlayerSkinPacket
// ============================================================================

/// Packet ID: 93
///
/// Updates a player's skin for other clients.
///
/// ## Version History
/// - v291: Legacy skin format
/// - v388: Full skin format with ImageData, animations
/// - v390: Added trustedSkin
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerSkinPacket.java
#[derive(Debug, Clone, Default)]
pub struct PlayerSkinPacket {
    /// UUID of the player whose skin is changing
    pub uuid: Uuid,
    /// The serialized skin data
    pub skin: SerializedSkin,
    /// New skin name
    pub new_skin_name: String,
    /// Old skin name
    pub old_skin_name: String,
    /// Whether this skin is trusted (v390+)
    pub trusted_skin: bool,
}

impl PlayerSkinPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 93;

    /// Create a new PlayerSkinPacket
    pub fn new(uuid: Uuid, skin: SerializedSkin) -> Self {
        Self {
            uuid,
            skin,
            new_skin_name: String::new(),
            old_skin_name: String::new(),
            trusted_skin: false,
        }
    }
}

impl BedrockPacket for PlayerSkinPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::PlayerSkin
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for PlayerSkinPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // UUID (16 bytes, little-endian)
        let (most, least) = self.uuid.as_u64_pair();
        buf.put_u64_le(most);
        buf.put_u64_le(least);

        if version < 388 {
            // v291: Legacy format
            self.skin.serialize_v291(buf);
            buf.write_string(&self.new_skin_name);
            buf.write_string(&self.old_skin_name);
        } else {
            // v388+: Full skin format
            self.skin.serialize(buf, version);
            buf.write_string(&self.new_skin_name);
            buf.write_string(&self.old_skin_name);

            // trustedSkin: added in v390, removed again in v2168 (folded into SerializedSkin).
            if (390..2168).contains(&version) {
                buf.put_u8(self.trusted_skin as u8);
            }
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        // UUID (16 bytes, little-endian)
        if buf.remaining() < 16 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let most = buf.get_u64_le();
        let least = buf.get_u64_le();
        let uuid = Uuid::from_u64_pair(most, least);

        let (skin, new_skin_name, old_skin_name, trusted_skin) = if version < 388 {
            // v291: Legacy format
            let skin = SerializedSkin::deserialize_v291(buf)?;
            let new_skin_name = buf.read_string()?;
            let old_skin_name = buf.read_string()?;
            (skin, new_skin_name, old_skin_name, false)
        } else {
            // v388+: Full skin format
            let skin = SerializedSkin::deserialize(buf, version)?;
            let new_skin_name = buf.read_string()?;
            let old_skin_name = buf.read_string()?;

            let trusted_skin = if (390..2168).contains(&version) && buf.remaining() > 0 {
                buf.get_u8() != 0
            } else {
                false
            };

            (skin, new_skin_name, old_skin_name, trusted_skin)
        };

        Ok(Self {
            uuid,
            skin,
            new_skin_name,
            old_skin_name,
            trusted_skin,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_v291() {
        let mut skin = SerializedSkin::new();
        skin.skin_id = "test_skin".to_string();
        skin.skin_data = ImageData::new(64, 64, vec![0u8; 16384]);
        skin.geometry_data = "{\"test\": true}".to_string();
        skin.premium = true;

        let packet = PlayerSkinPacket {
            uuid: Uuid::new_v4(),
            skin,
            new_skin_name: "new".to_string(),
            old_skin_name: "old".to_string(),
            trusted_skin: false,
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerSkinPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.uuid, packet.uuid);
        assert_eq!(decoded.skin.skin_id, "test_skin");
        assert!(decoded.skin.premium);
        assert_eq!(decoded.new_skin_name, "new");
        assert_eq!(decoded.old_skin_name, "old");
    }

    #[test]
    fn test_roundtrip_v390() {
        let mut skin = SerializedSkin::new();
        skin.skin_id = "persona_skin".to_string();
        skin.skin_resource_patch = "{\"geometry\":{\"default\":\"geo\"}}".to_string();
        skin.skin_data = ImageData::new(64, 64, vec![255u8; 16384]);
        skin.cape_data = ImageData::new(64, 32, vec![128u8; 8192]);
        skin.persona = true;
        skin.arm_size = "slim".to_string();
        skin.skin_color = "#FF0000".to_string();

        let packet = PlayerSkinPacket {
            uuid: Uuid::new_v4(),
            skin,
            new_skin_name: "persona".to_string(),
            old_skin_name: "default".to_string(),
            trusted_skin: true,
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 390).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerSkinPacket::deserialize(&mut read_buf, 390).unwrap();

        assert_eq!(decoded.skin.skin_id, "persona_skin");
        assert!(decoded.skin.persona);
        assert_eq!(decoded.skin.arm_size, "slim");
        assert_eq!(decoded.skin.skin_color, "#FF0000");
        assert!(decoded.trusted_skin);
    }

    #[test]
    fn test_roundtrip_v568() {
        let mut skin = SerializedSkin::new();
        skin.skin_id = "modern_skin".to_string();
        skin.play_fab_id = "playfab123".to_string();
        skin.skin_resource_patch = "{}".to_string();
        skin.skin_data = ImageData::new(64, 64, vec![0u8; 16384]);
        skin.geometry_data_engine_version = "1.0.0".to_string();
        skin.primary_user = true;
        skin.overriding_player_appearance = false;

        let packet = PlayerSkinPacket {
            uuid: Uuid::new_v4(),
            skin,
            new_skin_name: "".to_string(),
            old_skin_name: "".to_string(),
            trusted_skin: true,
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 568).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerSkinPacket::deserialize(&mut read_buf, 568).unwrap();

        assert_eq!(decoded.skin.play_fab_id, "playfab123");
        assert_eq!(decoded.skin.geometry_data_engine_version, "1.0.0");
        assert!(decoded.skin.primary_user);
        assert!(!decoded.skin.overriding_player_appearance);
    }

    #[test]
    fn test_roundtrip_v2168_drops_trusted_skin_from_wire() {
        let mut skin = SerializedSkin::new();
        skin.skin_id = "modern_skin".to_string();
        skin.skin_resource_patch = "{}".to_string();
        skin.skin_data = ImageData::new(64, 64, vec![0u8; 16384]);

        let packet = PlayerSkinPacket {
            uuid: Uuid::new_v4(),
            skin,
            new_skin_name: "new".to_string(),
            old_skin_name: "old".to_string(),
            trusted_skin: true,
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2168).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerSkinPacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());

        assert_eq!(decoded.skin.skin_id, "modern_skin");
        assert_eq!(decoded.new_skin_name, "new");
        assert_eq!(decoded.old_skin_name, "old");
        // trustedSkin is no longer on the wire at v2168+, so it always decodes to the default.
        assert!(!decoded.trusted_skin);
    }

    #[test]
    fn test_animation_data_v419() {
        let anim = AnimationData {
            image: ImageData::new(64, 64, vec![0u8; 16384]),
            texture_type: AnimatedTextureType::Face,
            frames: 30.0,
            expression_type: AnimationExpressionType::Blinking,
        };

        let mut buf = BytesMut::new();
        anim.serialize(&mut buf, 419);

        let mut read_buf = buf.freeze();
        let decoded = AnimationData::deserialize(&mut read_buf, 419).unwrap();

        assert_eq!(decoded.texture_type, AnimatedTextureType::Face);
        assert_eq!(decoded.frames, 30.0);
        assert_eq!(decoded.expression_type, AnimationExpressionType::Blinking);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(PlayerSkinPacket::PACKET_ID, 93);
        assert_eq!(PlayerSkinPacket::packet_id(), 93);
    }
}
