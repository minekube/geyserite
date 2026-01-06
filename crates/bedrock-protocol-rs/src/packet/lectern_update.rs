//! Lectern update packet
//!
//! Client-to-server packet for lectern interactions.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/LecternUpdatePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/LecternUpdatePacket.java
//!
//! Serializers: v340, v354 (added totalPages), v662 (removed droppingBook)
//!
//! Packet ID: 104

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::packet::start_game::Vector3i;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 104
///
/// Sent by the client when interacting with a lectern.
///
/// ## Version History
/// - v340: Initial version (page, blockPosition, droppingBook)
/// - v354: Added totalPages field
/// - v662: Removed droppingBook field
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/LecternUpdatePacket.java
#[derive(Debug, Clone, Default)]
pub struct LecternUpdatePacket {
    /// Current page number
    pub page: u8,
    /// Total number of pages (v354+)
    pub total_pages: u8,
    /// Block position of the lectern
    pub block_position: Vector3i,
    /// Whether the book is being dropped (deprecated in v662)
    pub dropping_book: bool,
}

impl LecternUpdatePacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 104;

    /// Create a new LecternUpdatePacket
    pub fn new(page: u8, block_position: Vector3i) -> Self {
        Self {
            page,
            total_pages: 0,
            block_position,
            dropping_book: false,
        }
    }

    /// Create with total pages
    pub fn with_total_pages(mut self, total_pages: u8) -> Self {
        self.total_pages = total_pages;
        self
    }
}

impl BedrockPacket for LecternUpdatePacket {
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

impl VersionedPacket for LecternUpdatePacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.put_u8(self.page);

        // v354+: total pages added
        if version >= 354 {
            buf.put_u8(self.total_pages);
        }

        // Block position as signed VarInts
        buf.write_var_int(self.block_position.x);
        buf.write_unsigned_var_int(self.block_position.y as u32);
        buf.write_var_int(self.block_position.z);

        // Pre-v662: droppingBook field
        if version < 662 {
            buf.put_u8(if self.dropping_book { 1 } else { 0 });
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let page = buf.get_u8();

        // v354+: total pages
        let total_pages = if version >= 354 {
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.get_u8()
        } else {
            0
        };

        // Block position
        let x = buf.read_var_int()?;
        let y = buf.read_unsigned_var_int()? as i32;
        let z = buf.read_var_int()?;
        let block_position = Vector3i { x, y, z };

        // Pre-v662: droppingBook
        let dropping_book = if version < 662 {
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.get_u8() != 0
        } else {
            false
        };

        Ok(Self {
            page,
            total_pages,
            block_position,
            dropping_book,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_v340() {
        let mut packet = LecternUpdatePacket::new(5, Vector3i { x: 100, y: 64, z: -50 });
        packet.dropping_book = true;

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 340).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LecternUpdatePacket::deserialize(&mut read_buf, 340).unwrap();

        assert_eq!(decoded.page, 5);
        assert_eq!(decoded.total_pages, 0); // Not present in v340
        assert_eq!(decoded.block_position.x, 100);
        assert_eq!(decoded.block_position.y, 64);
        assert_eq!(decoded.block_position.z, -50);
        assert!(decoded.dropping_book);
    }

    #[test]
    fn test_roundtrip_v354() {
        let packet = LecternUpdatePacket::new(3, Vector3i { x: 10, y: 70, z: 20 })
            .with_total_pages(15);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 354).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LecternUpdatePacket::deserialize(&mut read_buf, 354).unwrap();

        assert_eq!(decoded.page, 3);
        assert_eq!(decoded.total_pages, 15);
        assert_eq!(decoded.block_position.x, 10);
    }

    #[test]
    fn test_roundtrip_v662() {
        let packet = LecternUpdatePacket::new(7, Vector3i { x: -100, y: 32, z: 200 })
            .with_total_pages(20);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 662).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LecternUpdatePacket::deserialize(&mut read_buf, 662).unwrap();

        assert_eq!(decoded.page, 7);
        assert_eq!(decoded.total_pages, 20);
        assert!(!decoded.dropping_book); // Not present in v662
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(LecternUpdatePacket::PACKET_ID, 104);
        assert_eq!(LecternUpdatePacket::packet_id(), 104);
    }
}
