//! Update equip packet for horse/mount inventory
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/UpdateEquipPacket.java
//! Serializer: org/cloudburstmc/protocol/bedrock/codec/v291/serializer/UpdateEquipSerializer_v291.java
//!
//! This packet is sent to configure the equipment slots for mounts (horses, llamas, etc.)
//! It tells the client which items can go in which slots.

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::packet::VersionedPacket;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Update equip packet for mount inventory configuration
///
/// Sent when opening mount inventory to configure accepted items per slot.
#[derive(Debug, Clone, Default)]
pub struct UpdateEquipPacket {
    /// Window/container ID
    pub window_id: u8,
    /// Window type (ContainerType::HORSE = 12)
    pub window_type: u8,
    /// Size (appears unused)
    pub size: i32,
    /// Entity ID of the mount
    pub unique_entity_id: i64,
    /// NBT tag containing slot configuration
    pub tag: Vec<u8>,
}

impl UpdateEquipPacket {
    /// Create a new UpdateEquipPacket
    pub fn new(window_id: u8, window_type: u8, unique_entity_id: i64) -> Self {
        Self {
            window_id,
            window_type,
            size: 0,
            unique_entity_id,
            tag: Vec::new(),
        }
    }

    /// Create for a horse inventory
    pub fn horse(window_id: u8, entity_id: i64) -> Self {
        Self::new(window_id, 12, entity_id) // ContainerType::HORSE = 12
    }

    /// Set the NBT tag data
    pub fn with_tag(mut self, tag: Vec<u8>) -> Self {
        self.tag = tag;
        self
    }
}

impl VersionedPacket for UpdateEquipPacket {
    fn packet_id() -> u32 {
        81 // UpdateEquip packet ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.put_u8(self.window_id);
        buf.put_u8(self.window_type);
        buf.write_var_int(self.size);
        buf.write_var_long(self.unique_entity_id);
        // Write NBT tag (already serialized)
        buf.extend_from_slice(&self.tag);
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        if buf.remaining() < 2 {
            return Err(ProtocolError::BufferUnderflow);
        }

        let window_id = buf.get_u8();
        let window_type = buf.get_u8();
        let size = buf.read_var_int()?;
        let unique_entity_id = buf.read_var_long()?;

        // Read remaining bytes as NBT tag
        let tag = buf.to_vec();

        Ok(Self {
            window_id,
            window_type,
            size,
            unique_entity_id,
            tag,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_update_equip_creation() {
        let packet = UpdateEquipPacket::horse(1, 12345);
        assert_eq!(packet.window_id, 1);
        assert_eq!(packet.window_type, 12);
        assert_eq!(packet.unique_entity_id, 12345);
    }
}
