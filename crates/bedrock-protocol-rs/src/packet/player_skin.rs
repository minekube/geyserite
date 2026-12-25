//! Player skin packet
//!
//! Updates the skin of a player the client already has in its player list.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerSkinPacket.java
//! Ported from: org/cloudburstmc/protocol/bedrock/codec/v390/serializer/PlayerSkinSerializer_v390.java
//! Ported from: org/cloudburstmc/protocol/bedrock/codec/v2168/serializer/PlayerSkinSerializer_v2168.java

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;
use uuid::Uuid;

use super::player_list::{deserialize_skin, read_uuid, serialize_skin, write_uuid, SerializedSkin};
use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// The skin has the same layout as in the player list.
#[derive(Debug, Clone, Default)]
pub struct PlayerSkinPacket {
    /// UUID of the player whose skin is changing
    pub uuid: Uuid,
    /// The new skin
    pub skin: SerializedSkin,
    /// New skin name
    pub new_skin_name: String,
    /// Old skin name
    pub old_skin_name: String,
    /// On the wire before v2168 only. From then on it is part of the skin.
    pub trusted_skin: bool,
}

impl PlayerSkinPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 93;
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
        write_uuid(buf, &self.uuid);
        serialize_skin(buf, &self.skin, version)?;
        buf.write_string(&self.new_skin_name);
        buf.write_string(&self.old_skin_name);
        if version < 2168 {
            buf.put_u8(self.trusted_skin as u8);
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let uuid = read_uuid(buf)?;
        let skin = deserialize_skin(buf, version)?;
        let new_skin_name = buf.read_string()?;
        let old_skin_name = buf.read_string()?;
        let trusted_skin = if version >= 2168 {
            skin.trusted
        } else {
            // Java reads this only if the packet has it.
            buf.has_remaining() && buf.get_u8() != 0
        };
        Ok(Self { uuid, skin, new_skin_name, old_skin_name, trusted_skin })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packet() -> PlayerSkinPacket {
        PlayerSkinPacket {
            uuid: Uuid::from_u64_pair(1, 2),
            skin: SerializedSkin {
                skin_id: "s".to_string(),
                skin_width: 64,
                skin_height: 64,
                skin_data: vec![7; 64 * 64 * 4],
                arm_size: "slim".to_string(),
                skin_color: "#0".to_string(),
                trusted: true,
                ..Default::default()
            },
            new_skin_name: "new".to_string(),
            old_skin_name: "old".to_string(),
            trusted_skin: true,
        }
    }

    #[test]
    fn v2168_ends_with_the_skin_trust_and_hash_and_then_both_names() {
        let mut buf = BytesMut::new();
        packet().serialize(&mut buf, 2168).unwrap();
        assert!(buf.ends_with(b"\x04true\x00\x03new\x03old"), "{:?}", &buf[buf.len() - 20..]);

        let mut read = buf.freeze();
        let decoded = PlayerSkinPacket::deserialize(&mut read, 2168).unwrap();
        assert!(read.is_empty());
        assert_eq!(decoded.uuid, Uuid::from_u64_pair(1, 2));
        assert_eq!(decoded.skin.arm_size, "slim");
        assert!(decoded.trusted_skin);
    }

    #[test]
    fn older_versions_end_with_a_trusted_byte() {
        let mut buf = BytesMut::new();
        packet().serialize(&mut buf, 975).unwrap();
        assert!(buf.ends_with(b"\x03new\x03old\x01"));

        let mut read = buf.freeze();
        let decoded = PlayerSkinPacket::deserialize(&mut read, 975).unwrap();
        assert!(read.is_empty());
        assert_eq!(decoded.old_skin_name, "old");
        assert!(decoded.trusted_skin);
    }
}
