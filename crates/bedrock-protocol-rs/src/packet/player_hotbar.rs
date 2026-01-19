//! Player hotbar packet
//!
//! Sent to set the player's selected hotbar slot.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerHotbarPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PlayerHotbarPacket.java
//!
//! Packet ID: 48

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Container IDs for Bedrock
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/inventory/ContainerId.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i8)]
pub enum ContainerId {
    #[default]
    None = -1,
    Inventory = 0,
    First = 1,
    Last = 100,
    Offhand = 119,
    Armor = 120,
    Creative = 121,
    Hotbar = 122,
    FixedInventory = 123,
    Ui = 124,
}

impl ContainerId {
    /// Convert to wire format
    pub fn to_id(self) -> i8 {
        self as i8
    }

    /// Try to convert from wire format
    pub fn from_id(id: i8) -> Self {
        match id {
            -1 => Self::None,
            0 => Self::Inventory,
            1 => Self::First,
            100 => Self::Last,
            119 => Self::Offhand,
            120 => Self::Armor,
            121 => Self::Creative,
            122 => Self::Hotbar,
            123 => Self::FixedInventory,
            124 => Self::Ui,
            _ => Self::None, // Default for unknown IDs
        }
    }
}

/// Packet ID: 48
///
/// Sent to set the player's currently selected hotbar slot.
/// Can be sent by either client or server.
///
/// ## Version History
/// - v291: Base format
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerHotbarPacket.java
#[derive(Debug, Clone, Default)]
pub struct PlayerHotbarPacket {
    /// The selected hotbar slot (0-8)
    pub selected_hotbar_slot: u32,

    /// The container ID (usually inventory or hotbar)
    pub container_id: ContainerId,

    /// Whether to force selection of this slot
    pub select_hotbar_slot: bool,
}

impl BedrockPacket for PlayerHotbarPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown // Not yet in BedrockPacketType enum
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for PlayerHotbarPacket {
    fn packet_id() -> u32 {
        48
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.write_unsigned_var_int(self.selected_hotbar_slot);
        buf.put_i8(self.container_id.to_id());
        buf.put_u8(if self.select_hotbar_slot { 1 } else { 0 });
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let selected_hotbar_slot = buf.read_unsigned_var_int()?;

        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let container_id = ContainerId::from_id(buf.get_i8());

        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let select_hotbar_slot = buf.get_u8() != 0;

        Ok(Self {
            selected_hotbar_slot,
            container_id,
            select_hotbar_slot,
        })
    }
}

impl PlayerHotbarPacket {
    /// Create a new hotbar packet
    pub fn new(slot: u32, container_id: ContainerId, select: bool) -> Self {
        Self {
            selected_hotbar_slot: slot,
            container_id,
            select_hotbar_slot: select,
        }
    }

    /// Create a packet to select a hotbar slot in the player's inventory
    pub fn select_slot(slot: u32) -> Self {
        Self::new(slot, ContainerId::Inventory, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_player_hotbar_roundtrip() {
        let packet = PlayerHotbarPacket::select_slot(3);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerHotbarPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.selected_hotbar_slot, 3);
        assert_eq!(decoded.container_id, ContainerId::Inventory);
        assert!(decoded.select_hotbar_slot);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(PlayerHotbarPacket::packet_id(), 48);
    }
}
