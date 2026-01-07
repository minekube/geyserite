//! Position tracking DB server broadcast packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PositionTrackingDBServerBroadcastPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PositionTrackingDBServerBroadcastPacket.java
//!
//! Packet ID: 153

use bytes::{Buf, BufMut, Bytes, BytesMut};
use crate::packet::VersionedPacket;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Action type for position tracking broadcasts
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum BroadcastAction {
    /// Update the tracked position
    #[default]
    Update = 0,
    /// Destroy/remove the tracked position
    Destroy = 1,
    /// Position not found
    NotFound = 2,
}

impl BroadcastAction {
    /// Convert from u8 to BroadcastAction
    pub fn from_u8(value: u8) -> Result<Self, ProtocolError> {
        match value {
            0 => Ok(Self::Update),
            1 => Ok(Self::Destroy),
            2 => Ok(Self::NotFound),
            _ => Err(ProtocolError::InvalidEnumValue(value as i32)),
        }
    }
}

/// Packet ID: 153
///
/// Sent by the server in response to a PositionTrackingDBClientRequestPacket.
/// Contains the position data for lodestone/recovery compass tracking.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/PositionTrackingDBServerBroadcastPacket.java
#[derive(Debug, Clone)]
pub struct PositionTrackingDBServerBroadcastPacket {
    /// The action/response type
    pub action: BroadcastAction,
    /// The tracking ID being responded to
    pub tracking_id: i32,
    /// NBT compound containing position data (for UPDATE action)
    /// Contains: dim (int), id (string), version (byte), status (byte), pos (int list [x, y, z])
    pub tag: Option<nbtx::Value>,
}

impl Default for PositionTrackingDBServerBroadcastPacket {
    fn default() -> Self {
        Self {
            action: BroadcastAction::default(),
            tracking_id: 0,
            tag: None,
        }
    }
}

impl PositionTrackingDBServerBroadcastPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 153;

    /// Create a new UPDATE broadcast packet
    pub fn new_update(tracking_id: i32, tag: nbtx::Value) -> Self {
        Self {
            action: BroadcastAction::Update,
            tracking_id,
            tag: Some(tag),
        }
    }

    /// Create a new NOT_FOUND broadcast packet
    pub fn new_not_found(tracking_id: i32) -> Self {
        Self {
            action: BroadcastAction::NotFound,
            tracking_id,
            tag: None,
        }
    }

    /// Create a new DESTROY broadcast packet
    pub fn new_destroy(tracking_id: i32) -> Self {
        Self {
            action: BroadcastAction::Destroy,
            tracking_id,
            tag: None,
        }
    }

    /// Build NBT tag for a lodestone position update
    ///
    /// # Arguments
    /// * `tracking_id` - The tracking ID (used in the "id" field as hex string)
    /// * `bedrock_dimension` - The Bedrock dimension ID (0=overworld, 1=nether, 2=end)
    /// * `x` - X coordinate
    /// * `y` - Y coordinate
    /// * `z` - Z coordinate
    pub fn build_position_tag(tracking_id: i32, bedrock_dimension: i32, x: i32, y: i32, z: i32) -> nbtx::Value {
        use std::collections::HashMap;

        let mut tag = HashMap::new();
        tag.insert("dim".to_string(), nbtx::Value::Int(bedrock_dimension));
        tag.insert("id".to_string(), nbtx::Value::String(format!("0x{:08X}", tracking_id)));
        tag.insert("version".to_string(), nbtx::Value::Byte(1));
        tag.insert("status".to_string(), nbtx::Value::Byte(0));
        tag.insert("pos".to_string(), nbtx::Value::IntArray(vec![x, y, z]));

        nbtx::Value::Compound(tag)
    }
}

impl VersionedPacket for PositionTrackingDBServerBroadcastPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, _version: i32) -> Result<(), ProtocolError> {
        buf.put_u8(self.action as u8);
        buf.write_var_int(self.tracking_id);

        // Serialize NBT tag using network format (little-endian)
        // If tag is None, serialize an empty compound
        let tag_to_serialize = match &self.tag {
            Some(tag) => tag,
            None => &nbtx::Value::Compound(std::collections::HashMap::new()),
        };
        let nbt_bytes = nbtx::to_net_bytes(tag_to_serialize)
            .map_err(|e| ProtocolError::NbtError(format!("Failed to serialize NBT: {}", e)))?;
        buf.extend_from_slice(&nbt_bytes);

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, _version: i32) -> Result<Self, ProtocolError> {
        if buf.is_empty() {
            return Err(ProtocolError::BufferUnderflow);
        }

        let action = BroadcastAction::from_u8(buf.get_u8())?;
        let tracking_id = buf.read_var_int()?;

        // Deserialize NBT tag
        let tag = if buf.has_remaining() {
            let remaining = buf.to_vec();
            let mut cursor = std::io::Cursor::new(remaining);
            Some(nbtx::from_net_bytes::<nbtx::Value, _>(&mut cursor)
                .map_err(|e| ProtocolError::NbtError(format!("Failed to deserialize NBT: {}", e)))?)
        } else {
            None
        };

        Ok(Self {
            action,
            tracking_id,
            tag,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_not_found() {
        let packet = PositionTrackingDBServerBroadcastPacket::new_not_found(123);
        assert_eq!(packet.action, BroadcastAction::NotFound);
        assert_eq!(packet.tracking_id, 123);
    }

    #[test]
    fn test_update_with_position() {
        let tag = PositionTrackingDBServerBroadcastPacket::build_position_tag(
            1, // tracking_id
            0, // overworld
            100, 64, 200
        );

        let packet = PositionTrackingDBServerBroadcastPacket::new_update(1, tag);
        assert_eq!(packet.action, BroadcastAction::Update);
        assert_eq!(packet.tracking_id, 1);

        // Check NBT contents
        if let Some(nbtx::Value::Compound(map)) = &packet.tag {
            assert!(map.contains_key("dim"));
            assert!(map.contains_key("id"));
            assert!(map.contains_key("pos"));
        } else {
            panic!("Expected Some(compound tag)");
        }
    }

    #[test]
    fn test_roundtrip_not_found() {
        let original = PositionTrackingDBServerBroadcastPacket::new_not_found(456);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 407).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PositionTrackingDBServerBroadcastPacket::deserialize(&mut read_buf, 407).unwrap();

        assert_eq!(decoded.action, BroadcastAction::NotFound);
        assert_eq!(decoded.tracking_id, 456);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(PositionTrackingDBServerBroadcastPacket::packet_id(), 153);
        assert_eq!(PositionTrackingDBServerBroadcastPacket::PACKET_ID, 153);
    }

    #[test]
    fn test_actions() {
        assert_eq!(BroadcastAction::from_u8(0).unwrap(), BroadcastAction::Update);
        assert_eq!(BroadcastAction::from_u8(1).unwrap(), BroadcastAction::Destroy);
        assert_eq!(BroadcastAction::from_u8(2).unwrap(), BroadcastAction::NotFound);
        assert!(BroadcastAction::from_u8(3).is_err());
    }
}
