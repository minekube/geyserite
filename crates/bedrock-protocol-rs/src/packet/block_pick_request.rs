//! Block pick request packet.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/BlockPickRequestPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/BlockPickRequestPacket.java

use crate::packet::VersionedPacket;
use crate::types::{ProtocolError, Vector3i};
use bytes::{Buf, BufMut, Bytes, BytesMut};

#[derive(Debug, Clone, Default)]
pub struct BlockPickRequestPacket {
    pub block_position: Vector3i,
    pub add_user_data: bool,
    pub hotbar_slot: u8,
}
impl BlockPickRequestPacket {
    pub const PACKET_ID: u32 = 34;
}
impl VersionedPacket for BlockPickRequestPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }
    fn serialize(&self, b: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        self.block_position.serialize_var(b);
        b.put_u8(self.add_user_data as u8);
        b.put_u8(self.hotbar_slot);
        Ok(())
    }
    fn deserialize(b: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let block_position = Vector3i::deserialize_var(b)?;
        if b.remaining() < 2 {
            return Err(ProtocolError::BufferUnderflow);
        }
        Ok(Self { block_position, add_user_data: b.get_u8() != 0, hotbar_slot: b.get_u8() })
    }
}
