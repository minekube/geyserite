//! Update adventure settings packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/UpdateAdventureSettingsPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/UpdateAdventureSettingsPacket.java
//!
//! Packet ID: 188
//!
//! Updates adventure mode settings for the player. Introduced in v534 as a
//! replacement for some functionality in AdventureSettingsPacket.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use crate::packet::VersionedPacket;
use crate::types::ProtocolError;

/// Packet ID: 188
///
/// Updates adventure mode settings for the player.
///
/// ## Version History
/// - v534: Introduced (split from AdventureSettingsPacket)
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/UpdateAdventureSettingsPacket.java
#[derive(Debug, Clone, Default)]
pub struct UpdateAdventureSettingsPacket {
    /// Whether player vs mob combat is disabled
    pub no_pvm: bool,
    /// Whether mob vs player combat is disabled
    pub no_mvp: bool,
    /// Whether the world is immutable (no building/breaking)
    pub immutable_world: bool,
    /// Whether player name tags are shown
    pub show_name_tags: bool,
    /// Whether auto-jump is enabled
    pub auto_jump: bool,
}

impl UpdateAdventureSettingsPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 188;

    /// Create a new UpdateAdventureSettingsPacket with default values
    pub fn new() -> Self {
        Self::default()
    }

    /// Builder method for no_pvm
    pub fn with_no_pvm(mut self, value: bool) -> Self {
        self.no_pvm = value;
        self
    }

    /// Builder method for no_mvp
    pub fn with_no_mvp(mut self, value: bool) -> Self {
        self.no_mvp = value;
        self
    }

    /// Builder method for immutable_world
    pub fn with_immutable_world(mut self, value: bool) -> Self {
        self.immutable_world = value;
        self
    }

    /// Builder method for show_name_tags
    pub fn with_show_name_tags(mut self, value: bool) -> Self {
        self.show_name_tags = value;
        self
    }

    /// Builder method for auto_jump
    pub fn with_auto_jump(mut self, value: bool) -> Self {
        self.auto_jump = value;
        self
    }
}

impl VersionedPacket for UpdateAdventureSettingsPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.put_u8(if self.no_pvm { 1 } else { 0 });
        buf.put_u8(if self.no_mvp { 1 } else { 0 });
        buf.put_u8(if self.immutable_world { 1 } else { 0 });
        buf.put_u8(if self.show_name_tags { 1 } else { 0 });
        buf.put_u8(if self.auto_jump { 1 } else { 0 });
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        if buf.remaining() < 5 {
            return Err(ProtocolError::BufferUnderflow);
        }

        Ok(Self {
            no_pvm: buf.get_u8() != 0,
            no_mvp: buf.get_u8() != 0,
            immutable_world: buf.get_u8() != 0,
            show_name_tags: buf.get_u8() != 0,
            auto_jump: buf.get_u8() != 0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_all_false() {
        let original = UpdateAdventureSettingsPacket::new();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 534).unwrap();

        assert_eq!(buf.len(), 5); // 5 booleans

        let mut read_buf = buf.freeze();
        let decoded = UpdateAdventureSettingsPacket::deserialize(&mut read_buf, 534).unwrap();

        assert!(!decoded.no_pvm);
        assert!(!decoded.no_mvp);
        assert!(!decoded.immutable_world);
        assert!(!decoded.show_name_tags);
        assert!(!decoded.auto_jump);
    }

    #[test]
    fn test_roundtrip_all_true() {
        let original = UpdateAdventureSettingsPacket::new()
            .with_no_pvm(true)
            .with_no_mvp(true)
            .with_immutable_world(true)
            .with_show_name_tags(true)
            .with_auto_jump(true);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 534).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UpdateAdventureSettingsPacket::deserialize(&mut read_buf, 534).unwrap();

        assert!(decoded.no_pvm);
        assert!(decoded.no_mvp);
        assert!(decoded.immutable_world);
        assert!(decoded.show_name_tags);
        assert!(decoded.auto_jump);
    }

    #[test]
    fn test_roundtrip_mixed() {
        let original = UpdateAdventureSettingsPacket::new()
            .with_no_pvm(true)
            .with_show_name_tags(true);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 534).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UpdateAdventureSettingsPacket::deserialize(&mut read_buf, 534).unwrap();

        assert!(decoded.no_pvm);
        assert!(!decoded.no_mvp);
        assert!(!decoded.immutable_world);
        assert!(decoded.show_name_tags);
        assert!(!decoded.auto_jump);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(UpdateAdventureSettingsPacket::packet_id(), 188);
    }
}
