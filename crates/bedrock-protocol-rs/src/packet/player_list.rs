//! Player list packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerListPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PlayerListPacket.java
//!
//! Packet ID: 63
//!
//! Sent to add or remove players from the player list (tab list).

use bytes::{Buf, BufMut, Bytes, BytesMut};
use uuid::Uuid;

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Player list action type
///
/// At v2168+ the wire format moved this from the packet to each entry (`Entry.action`,
/// `PlayerListPacket.action` is deprecated but still present), which would in principle let one
/// packet mix adds and removes. This port keeps the pre-2168 one-action-per-packet model because
/// Geyser itself never constructs a mixed packet - it always sets the packet-level action and
/// every entry's action to the same value (see `PlayerListUtils.java`).
#[derive(Debug, Clone)]
pub enum PlayerListAction {
    /// Add players to the list
    Add(Vec<PlayerListEntry>),
    /// Remove players from the list
    Remove(Vec<Uuid>),
}

impl Default for PlayerListAction {
    fn default() -> Self {
        PlayerListAction::Remove(Vec::new())
    }
}

/// Player list entry for ADD action
#[derive(Debug, Clone, Default)]
pub struct PlayerListEntry {
    /// Player UUID
    pub uuid: Uuid,
    /// Entity unique ID
    pub entity_id: i64,
    /// Player name
    pub name: String,
    /// Xbox user ID
    pub xuid: String,
    /// Platform chat ID
    pub platform_chat_id: String,
    /// Build platform (device type)
    pub build_platform: i32,
    /// Serialized skin data
    pub skin: SerializedSkin,
    /// Whether the player is a teacher (Education Edition)
    pub teacher: bool,
    /// Whether the player is a host
    pub host: bool,
    /// Whether the player is a sub-client (v649+)
    pub sub_client: bool,
    /// Player name color as ARGB (v800+)
    pub color: u32,
    /// Whether the skin is trusted (v390+)
    pub trusted_skin: bool,
}

/// Serialized skin data
#[derive(Debug, Clone, Default)]
pub struct SerializedSkin {
    /// Skin ID
    pub skin_id: String,
    /// Play fab ID
    pub play_fab_id: String,
    /// Skin resource patch (JSON)
    pub skin_resource_patch: String,
    /// Skin width
    pub skin_width: u32,
    /// Skin height
    pub skin_height: u32,
    /// Skin data (RGBA)
    pub skin_data: Vec<u8>,
    /// Animations
    pub animations: Vec<AnimationData>,
    /// Cape width
    pub cape_width: u32,
    /// Cape height
    pub cape_height: u32,
    /// Cape data (RGBA)
    pub cape_data: Vec<u8>,
    /// Geometry data (JSON)
    pub geometry_data: String,
    /// Geometry data engine version
    pub geometry_data_engine_version: String,
    /// Animation data (JSON)
    pub animation_data: String,
    /// Cape ID
    pub cape_id: String,
    /// Full skin ID
    pub full_skin_id: String,
    /// Arm size ("wide" or "slim")
    pub arm_size: String,
    /// Skin color
    pub skin_color: String,
    /// Persona pieces
    pub persona_pieces: Vec<PersonaPieceData>,
    /// Tint colors
    pub tint_colors: Vec<PersonaPieceTintData>,
    /// Whether this is a premium skin
    pub premium: bool,
    /// Whether this is a persona skin
    pub persona: bool,
    /// Whether cape on classic skin
    pub cape_on_classic: bool,
    /// Whether this is a primary user skin
    pub primary_user: bool,
    /// Override arm size
    pub override_arm_size: bool,
}

/// Animation data
#[derive(Debug, Clone, Default)]
pub struct AnimationData {
    /// Image width
    pub width: u32,
    /// Image height
    pub height: u32,
    /// Image data
    pub data: Vec<u8>,
    /// Animation type
    pub animation_type: u32,
    /// Frame count
    pub frames: f32,
    /// Expression type
    pub expression_type: u32,
}

/// Persona piece data
#[derive(Debug, Clone, Default)]
pub struct PersonaPieceData {
    /// Piece ID
    pub id: String,
    /// Piece type
    pub piece_type: String,
    /// Pack ID
    pub pack_id: String,
    /// Is default piece
    pub default: bool,
    /// Product ID
    pub product_id: String,
}

/// Persona piece tint data
#[derive(Debug, Clone, Default)]
pub struct PersonaPieceTintData {
    /// Piece type
    pub piece_type: String,
    /// Colors (usually 4 hex color strings)
    pub colors: Vec<String>,
}

/// Packet ID: 63
///
/// Player list (tab list) packet.
#[derive(Debug, Clone, Default)]
pub struct PlayerListPacket {
    /// The action (add or remove)
    pub action: PlayerListAction,
}

impl PlayerListPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 63;

    /// Create an add player list packet
    pub fn add(entries: Vec<PlayerListEntry>) -> Self {
        Self {
            action: PlayerListAction::Add(entries),
        }
    }

    /// Create a remove player list packet
    pub fn remove(uuids: Vec<Uuid>) -> Self {
        Self {
            action: PlayerListAction::Remove(uuids),
        }
    }
}

impl BedrockPacket for PlayerListPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::PlayerList
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for PlayerListPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // v2168 moves the action from the packet to each entry, and drops the trailing
        // trusted-skin boolean array (trustedSkin moved into SerializedSkin). Geyser itself
        // always sets the packet-level and every entry's action to the same value (see
        // PlayerListUtils.java), so deriving each entry's action from `self.action` here is
        // faithful to how this packet is ever actually constructed - see `PlayerListAction`'s
        // doc comment for why this port doesn't model truly mixed per-entry actions.
        if version >= 2168 {
            match &self.action {
                PlayerListAction::Add(entries) => {
                    buf.write_unsigned_var_int(entries.len() as u32);
                    for entry in entries {
                        buf.write_unsigned_var_int(1); // redundant is-add flag
                        buf.put_u8(0); // Action::ADD ordinal
                        serialize_player_entry(buf, entry, version)?;
                    }
                }
                PlayerListAction::Remove(uuids) => {
                    buf.write_unsigned_var_int(uuids.len() as u32);
                    for uuid in uuids {
                        buf.write_unsigned_var_int(0); // redundant is-add flag
                        buf.put_u8(1); // Action::REMOVE ordinal
                        write_uuid(buf, uuid);
                    }
                }
            }
            return Ok(());
        }

        match &self.action {
            PlayerListAction::Add(entries) => {
                buf.put_u8(0); // Add type
                buf.write_unsigned_var_int(entries.len() as u32);
                for entry in entries {
                    serialize_player_entry(buf, entry, version)?;
                }
                // Verified skins (v390+)
                if version >= 390 {
                    for entry in entries {
                        buf.put_u8(if entry.trusted_skin { 1 } else { 0 });
                    }
                }
            }
            PlayerListAction::Remove(uuids) => {
                buf.put_u8(1); // Remove type
                buf.write_unsigned_var_int(uuids.len() as u32);
                for uuid in uuids {
                    write_uuid(buf, uuid);
                }
            }
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        if version >= 2168 {
            let count = buf.read_unsigned_var_int()? as usize;
            let mut entries = Vec::new();
            let mut uuids = Vec::new();
            for _ in 0..count {
                let _is_add_flag = buf.read_unsigned_var_int()?;
                let action_ordinal = buf.get_u8();
                if action_ordinal == 0 {
                    entries.push(deserialize_player_entry(buf, version)?);
                } else {
                    uuids.push(read_uuid(buf)?);
                }
            }
            // This port's PlayerListAction doesn't model truly mixed per-entry actions (see the
            // doc comment on serialize's v2168 branch) - prefer the ADD entries when both are
            // present, since no real sender mixes them within one packet.
            let action = if !entries.is_empty() {
                PlayerListAction::Add(entries)
            } else {
                PlayerListAction::Remove(uuids)
            };
            return Ok(Self { action });
        }

        let action_type = buf.get_u8();
        let count = buf.read_unsigned_var_int()? as usize;

        let action = if action_type == 0 {
            // Add
            let mut entries = Vec::with_capacity(count);
            for _ in 0..count {
                entries.push(deserialize_player_entry(buf, version)?);
            }
            // Verified skins
            if version >= 390 && !entries.is_empty() {
                for entry in &mut entries {
                    entry.trusted_skin = buf.get_u8() != 0;
                }
            }
            PlayerListAction::Add(entries)
        } else {
            // Remove
            let mut uuids = Vec::with_capacity(count);
            for _ in 0..count {
                uuids.push(read_uuid(buf)?);
            }
            PlayerListAction::Remove(uuids)
        };

        Ok(Self { action })
    }
}

fn write_uuid(buf: &mut BytesMut, uuid: &Uuid) {
    let bytes = uuid.as_bytes();
    // Bedrock uses little-endian UUID format
    buf.put_u64_le(u64::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7]]));
    buf.put_u64_le(u64::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]]));
}

fn read_uuid(buf: &mut Bytes) -> Result<Uuid, ProtocolError> {
    if buf.remaining() < 16 {
        return Err(ProtocolError::BufferUnderflow);
    }
    let low = buf.get_u64_le();
    let high = buf.get_u64_le();
    let bytes: [u8; 16] = [
        (low >> 56) as u8, (low >> 48) as u8, (low >> 40) as u8, (low >> 32) as u8,
        (low >> 24) as u8, (low >> 16) as u8, (low >> 8) as u8, low as u8,
        (high >> 56) as u8, (high >> 48) as u8, (high >> 40) as u8, (high >> 32) as u8,
        (high >> 24) as u8, (high >> 16) as u8, (high >> 8) as u8, high as u8,
    ];
    Ok(Uuid::from_bytes(bytes))
}

fn serialize_player_entry(buf: &mut BytesMut, entry: &PlayerListEntry, version: i32) -> Result<(), ProtocolError> {
    write_uuid(buf, &entry.uuid);
    buf.write_var_long(entry.entity_id);
    buf.write_string(&entry.name);
    buf.write_string(&entry.xuid);
    buf.write_string(&entry.platform_chat_id);
    buf.put_i32_le(entry.build_platform);
    serialize_skin(buf, &entry.skin, version)?;
    buf.put_u8(if entry.teacher { 1 } else { 0 });
    buf.put_u8(if entry.host { 1 } else { 0 });
    // v649+: sub_client field
    if version >= 649 {
        buf.put_u8(if entry.sub_client { 1 } else { 0 });
    }
    // v800+: color field (ARGB as little-endian i32)
    if version >= 800 {
        buf.put_i32_le(entry.color as i32);
    }
    Ok(())
}

fn deserialize_player_entry(buf: &mut Bytes, version: i32) -> Result<PlayerListEntry, ProtocolError> {
    let uuid = read_uuid(buf)?;
    let entity_id = buf.read_var_long()?;
    let name = buf.read_string()?;
    let xuid = buf.read_string()?;
    let platform_chat_id = buf.read_string()?;
    let build_platform = buf.get_i32_le();
    let skin = deserialize_skin(buf, version)?;
    let teacher = buf.get_u8() != 0;
    let host = buf.get_u8() != 0;
    // v649+: sub_client field
    let sub_client = if version >= 649 { buf.get_u8() != 0 } else { false };
    // v800+: color field (ARGB as little-endian i32)
    let color = if version >= 800 { buf.get_i32_le() as u32 } else { 0 };

    Ok(PlayerListEntry {
        uuid,
        entity_id,
        name,
        xuid,
        platform_chat_id,
        build_platform,
        skin,
        teacher,
        host,
        sub_client,
        color,
        trusted_skin: false, // Set later if version >= 390
    })
}

fn serialize_skin(buf: &mut BytesMut, skin: &SerializedSkin, version: i32) -> Result<(), ProtocolError> {
    buf.write_string(&skin.skin_id);
    if version >= 390 {
        buf.write_string(&skin.play_fab_id);
    }
    buf.write_string(&skin.skin_resource_patch);
    buf.put_u32_le(skin.skin_width);
    buf.put_u32_le(skin.skin_height);
    buf.write_unsigned_var_int(skin.skin_data.len() as u32);
    buf.put_slice(&skin.skin_data);

    // Animations
    buf.put_u32_le(skin.animations.len() as u32);
    for anim in &skin.animations {
        buf.put_u32_le(anim.width);
        buf.put_u32_le(anim.height);
        buf.write_unsigned_var_int(anim.data.len() as u32);
        buf.put_slice(&anim.data);
        buf.put_u32_le(anim.animation_type);
        buf.put_f32_le(anim.frames);
        if version >= 428 {
            buf.put_u32_le(anim.expression_type);
        }
    }

    buf.put_u32_le(skin.cape_width);
    buf.put_u32_le(skin.cape_height);
    buf.write_unsigned_var_int(skin.cape_data.len() as u32);
    buf.put_slice(&skin.cape_data);
    buf.write_string(&skin.geometry_data);
    if version >= 440 {
        buf.write_string(&skin.geometry_data_engine_version);
    }
    buf.write_string(&skin.animation_data);
    if version >= 390 {
        buf.write_string(&skin.cape_id);
        buf.write_string(&skin.full_skin_id);
        buf.write_string(&skin.arm_size);
        buf.write_string(&skin.skin_color);

        // Persona pieces
        buf.put_u32_le(skin.persona_pieces.len() as u32);
        for piece in &skin.persona_pieces {
            buf.write_string(&piece.id);
            buf.write_string(&piece.piece_type);
            buf.write_string(&piece.pack_id);
            buf.put_u8(if piece.default { 1 } else { 0 });
            buf.write_string(&piece.product_id);
        }

        // Tint colors
        buf.put_u32_le(skin.tint_colors.len() as u32);
        for tint in &skin.tint_colors {
            buf.write_string(&tint.piece_type);
            buf.put_u32_le(tint.colors.len() as u32);
            for color in &tint.colors {
                buf.write_string(color);
            }
        }
    }

    buf.put_u8(if skin.premium { 1 } else { 0 });
    buf.put_u8(if skin.persona { 1 } else { 0 });
    buf.put_u8(if skin.cape_on_classic { 1 } else { 0 });
    if version >= 390 {
        buf.put_u8(if skin.primary_user { 1 } else { 0 });
    }
    if version >= 671 {
        buf.put_u8(if skin.override_arm_size { 1 } else { 0 });
    }

    Ok(())
}

fn deserialize_skin(buf: &mut Bytes, version: i32) -> Result<SerializedSkin, ProtocolError> {
    let skin_id = buf.read_string()?;
    let play_fab_id = if version >= 390 { buf.read_string()? } else { String::new() };
    let skin_resource_patch = buf.read_string()?;
    let skin_width = buf.get_u32_le();
    let skin_height = buf.get_u32_le();
    let skin_data_len = buf.read_unsigned_var_int()? as usize;
    let mut skin_data = vec![0u8; skin_data_len];
    buf.copy_to_slice(&mut skin_data);

    // Animations
    let anim_count = buf.get_u32_le() as usize;
    let mut animations = Vec::with_capacity(anim_count);
    for _ in 0..anim_count {
        let width = buf.get_u32_le();
        let height = buf.get_u32_le();
        let data_len = buf.read_unsigned_var_int()? as usize;
        let mut data = vec![0u8; data_len];
        buf.copy_to_slice(&mut data);
        let animation_type = buf.get_u32_le();
        let frames = buf.get_f32_le();
        let expression_type = if version >= 428 { buf.get_u32_le() } else { 0 };
        animations.push(AnimationData {
            width,
            height,
            data,
            animation_type,
            frames,
            expression_type,
        });
    }

    let cape_width = buf.get_u32_le();
    let cape_height = buf.get_u32_le();
    let cape_data_len = buf.read_unsigned_var_int()? as usize;
    let mut cape_data = vec![0u8; cape_data_len];
    buf.copy_to_slice(&mut cape_data);
    let geometry_data = buf.read_string()?;
    let geometry_data_engine_version = if version >= 440 { buf.read_string()? } else { String::new() };
    let animation_data = buf.read_string()?;

    let (cape_id, full_skin_id, arm_size, skin_color, persona_pieces, tint_colors) = if version >= 390 {
        let cape_id = buf.read_string()?;
        let full_skin_id = buf.read_string()?;
        let arm_size = buf.read_string()?;
        let skin_color = buf.read_string()?;

        let piece_count = buf.get_u32_le() as usize;
        let mut persona_pieces = Vec::with_capacity(piece_count);
        for _ in 0..piece_count {
            persona_pieces.push(PersonaPieceData {
                id: buf.read_string()?,
                piece_type: buf.read_string()?,
                pack_id: buf.read_string()?,
                default: buf.get_u8() != 0,
                product_id: buf.read_string()?,
            });
        }

        let tint_count = buf.get_u32_le() as usize;
        let mut tint_colors = Vec::with_capacity(tint_count);
        for _ in 0..tint_count {
            let piece_type = buf.read_string()?;
            let color_count = buf.get_u32_le() as usize;
            let mut colors = Vec::with_capacity(color_count);
            for _ in 0..color_count {
                colors.push(buf.read_string()?);
            }
            tint_colors.push(PersonaPieceTintData { piece_type, colors });
        }

        (cape_id, full_skin_id, arm_size, skin_color, persona_pieces, tint_colors)
    } else {
        (String::new(), String::new(), String::new(), String::new(), Vec::new(), Vec::new())
    };

    let premium = buf.get_u8() != 0;
    let persona = buf.get_u8() != 0;
    let cape_on_classic = buf.get_u8() != 0;
    let primary_user = if version >= 390 { buf.get_u8() != 0 } else { false };
    let override_arm_size = if version >= 671 { buf.get_u8() != 0 } else { false };

    Ok(SerializedSkin {
        skin_id,
        play_fab_id,
        skin_resource_patch,
        skin_width,
        skin_height,
        skin_data,
        animations,
        cape_width,
        cape_height,
        cape_data,
        geometry_data,
        geometry_data_engine_version,
        animation_data,
        cape_id,
        full_skin_id,
        arm_size,
        skin_color,
        persona_pieces,
        tint_colors,
        premium,
        persona,
        cape_on_classic,
        primary_user,
        override_arm_size,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_entry() -> PlayerListEntry {
        PlayerListEntry {
            uuid: Uuid::new_v4(),
            entity_id: 42,
            name: "Steve".to_string(),
            xuid: "12345".to_string(),
            platform_chat_id: String::new(),
            build_platform: 1,
            skin: SerializedSkin::default(),
            teacher: false,
            host: false,
            sub_client: false,
            color: 0xFFAABBCC,
            trusted_skin: true,
        }
    }

    #[test]
    fn test_roundtrip_v2168_add() {
        let entry = sample_entry();
        let original = PlayerListPacket {
            action: PlayerListAction::Add(vec![entry.clone()]),
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 2168).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerListPacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());

        match decoded.action {
            PlayerListAction::Add(entries) => {
                assert_eq!(entries.len(), 1);
                assert_eq!(entries[0].uuid, entry.uuid);
                assert_eq!(entries[0].entity_id, 42);
                assert_eq!(entries[0].name, "Steve");
                assert_eq!(entries[0].color, 0xFFAABBCC);
            }
            PlayerListAction::Remove(_) => panic!("expected Add action"),
        }
    }

    #[test]
    fn test_roundtrip_v2168_remove() {
        let uuid = Uuid::new_v4();
        let original = PlayerListPacket {
            action: PlayerListAction::Remove(vec![uuid]),
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 2168).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerListPacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());

        match decoded.action {
            PlayerListAction::Remove(uuids) => assert_eq!(uuids, vec![uuid]),
            PlayerListAction::Add(_) => panic!("expected Remove action"),
        }
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(PlayerListPacket::packet_id(), 63);
    }
}
