//! Entity pick request packet.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/EntityPickRequestPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/EntityPickRequestPacket.java

use crate::packet::VersionedPacket;
use crate::types::ProtocolError;
use bytes::{Buf, BufMut, Bytes, BytesMut};
#[derive(Debug, Clone, Default)]
pub struct EntityPickRequestPacket {
    pub runtime_entity_id: u64,
    pub hotbar_slot: u8,
    pub with_data: bool,
}
impl EntityPickRequestPacket {
    pub const PACKET_ID: u32 = 35;
}
impl VersionedPacket for EntityPickRequestPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }
    fn serialize(&self, b: &mut BytesMut, v: i32) -> Result<(), ProtocolError> {
        b.put_u64_le(self.runtime_entity_id);
        b.put_u8(self.hotbar_slot);
        if v >= 465 {
            b.put_u8(self.with_data as u8);
        }
        Ok(())
    }
    fn deserialize(b: &mut Bytes, v: i32) -> Result<Self, ProtocolError> {
        if b.remaining() < 9 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let runtime_entity_id = b.get_u64_le();
        let hotbar_slot = b.get_u8();
        let with_data = if v >= 465 {
            if !b.has_remaining() {
                return Err(ProtocolError::BufferUnderflow);
            }
            b.get_u8() != 0
        } else {
            false
        };
        Ok(Self { runtime_entity_id, hotbar_slot, with_data })
    }
}
