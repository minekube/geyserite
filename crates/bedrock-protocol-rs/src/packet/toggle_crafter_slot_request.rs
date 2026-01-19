//! Toggle crafter slot request packet
//!
//! Sent by client to toggle a slot in a crafter block.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ToggleCrafterSlotRequestPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ToggleCrafterSlotRequestPacket.java
//!
//! Packet ID: 306 (since v630)

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::packet::network_chunk_publisher_update::BlockPos;
use crate::types::ProtocolError;

/// Packet ID: 306
///
/// Client request to toggle a slot in a crafter block (enable/disable).
///
/// @since v630
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ToggleCrafterSlotRequestPacket.java
#[derive(Debug, Clone, Default)]
pub struct ToggleCrafterSlotRequestPacket {
    /// Position of the crafter block
    pub block_position: BlockPos,

    /// Slot index to toggle
    pub slot: u8,

    /// Whether the slot should be disabled
    pub disabled: bool,
}

impl BedrockPacket for ToggleCrafterSlotRequestPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for ToggleCrafterSlotRequestPacket {
    fn packet_id() -> u32 {
        306
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.put_i32_le(self.block_position.x);
        buf.put_i32_le(self.block_position.y);
        buf.put_i32_le(self.block_position.z);
        buf.put_u8(self.slot);
        buf.put_u8(if self.disabled { 1 } else { 0 });
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        if buf.remaining() < 14 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let x = buf.get_i32_le();
        let y = buf.get_i32_le();
        let z = buf.get_i32_le();
        let slot = buf.get_u8();
        let disabled = buf.get_u8() != 0;

        Ok(Self {
            block_position: BlockPos { x, y, z },
            slot,
            disabled,
        })
    }
}

impl ToggleCrafterSlotRequestPacket {
    /// Create a new toggle crafter slot request
    pub fn new(block_position: BlockPos, slot: u8, disabled: bool) -> Self {
        Self {
            block_position,
            slot,
            disabled,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_toggle_crafter_slot_request_roundtrip() {
        let original = ToggleCrafterSlotRequestPacket::new(
            BlockPos { x: 100, y: 64, z: -200 },
            5,
            true,
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 630).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ToggleCrafterSlotRequestPacket::deserialize(&mut read_buf, 630).unwrap();

        assert_eq!(decoded.block_position.x, 100);
        assert_eq!(decoded.block_position.y, 64);
        assert_eq!(decoded.block_position.z, -200);
        assert_eq!(decoded.slot, 5);
        assert!(decoded.disabled);
    }

    #[test]
    fn test_enable_slot() {
        let original = ToggleCrafterSlotRequestPacket::new(
            BlockPos { x: 0, y: 0, z: 0 },
            0,
            false,
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 630).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ToggleCrafterSlotRequestPacket::deserialize(&mut read_buf, 630).unwrap();

        assert!(!decoded.disabled);
    }
}
