//! Set player inventory options packet
//!
//! Controls the player's inventory UI layout and tabs.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetPlayerInventoryOptionsPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SetPlayerInventoryOptionsPacket.java
//!
//! Packet ID: 227 (since v630)

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Left inventory tab type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum InventoryTabLeft {
    #[default]
    None = 0,
    RecipeConstruction = 1,
    RecipeEquipment = 2,
    RecipeItems = 3,
    RecipeNature = 4,
    RecipeSearch = 5,
    Survival = 6,
}

impl TryFrom<i32> for InventoryTabLeft {
    type Error = ProtocolError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::None),
            1 => Ok(Self::RecipeConstruction),
            2 => Ok(Self::RecipeEquipment),
            3 => Ok(Self::RecipeItems),
            4 => Ok(Self::RecipeNature),
            5 => Ok(Self::RecipeSearch),
            6 => Ok(Self::Survival),
            _ => Err(ProtocolError::InvalidEnumValue(value)),
        }
    }
}

/// Right inventory tab type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum InventoryTabRight {
    #[default]
    None = 0,
    FullScreen = 1,
    Crafting = 2,
    Armor = 3,
}

impl TryFrom<i32> for InventoryTabRight {
    type Error = ProtocolError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::None),
            1 => Ok(Self::FullScreen),
            2 => Ok(Self::Crafting),
            3 => Ok(Self::Armor),
            _ => Err(ProtocolError::InvalidEnumValue(value)),
        }
    }
}

/// Inventory layout type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum InventoryLayout {
    #[default]
    None = 0,
    Survival = 1,
    RecipeBook = 2,
    Creative = 3,
}

impl TryFrom<i32> for InventoryLayout {
    type Error = ProtocolError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::None),
            1 => Ok(Self::Survival),
            2 => Ok(Self::RecipeBook),
            3 => Ok(Self::Creative),
            _ => Err(ProtocolError::InvalidEnumValue(value)),
        }
    }
}

/// Packet ID: 227
///
/// Controls the player's inventory UI layout and active tabs.
///
/// @since v630
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/SetPlayerInventoryOptionsPacket.java
#[derive(Debug, Clone, Default)]
pub struct SetPlayerInventoryOptionsPacket {
    /// Left tab selection
    pub left_tab: InventoryTabLeft,

    /// Right tab selection
    pub right_tab: InventoryTabRight,

    /// Whether filtering is enabled
    pub filtering: bool,

    /// Main inventory layout
    pub layout: InventoryLayout,

    /// Crafting area layout
    pub crafting_layout: InventoryLayout,
}

impl BedrockPacket for SetPlayerInventoryOptionsPacket {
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

impl VersionedPacket for SetPlayerInventoryOptionsPacket {
    fn packet_id() -> u32 {
        227
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.write_var_int(self.left_tab as i32);
        buf.write_var_int(self.right_tab as i32);
        buf.put_u8(if self.filtering { 1 } else { 0 });
        buf.write_var_int(self.layout as i32);
        buf.write_var_int(self.crafting_layout as i32);
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let left_tab = InventoryTabLeft::try_from(buf.read_var_int()?)?;
        let right_tab = InventoryTabRight::try_from(buf.read_var_int()?)?;
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let filtering = buf.get_u8() != 0;
        let layout = InventoryLayout::try_from(buf.read_var_int()?)?;
        let crafting_layout = InventoryLayout::try_from(buf.read_var_int()?)?;

        Ok(Self {
            left_tab,
            right_tab,
            filtering,
            layout,
            crafting_layout,
        })
    }
}

impl SetPlayerInventoryOptionsPacket {
    /// Create a new packet with default options
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a survival mode inventory layout
    pub fn survival() -> Self {
        Self {
            left_tab: InventoryTabLeft::Survival,
            right_tab: InventoryTabRight::None,
            filtering: false,
            layout: InventoryLayout::Survival,
            crafting_layout: InventoryLayout::Survival,
        }
    }

    /// Create a creative mode inventory layout
    pub fn creative() -> Self {
        Self {
            left_tab: InventoryTabLeft::RecipeItems,
            right_tab: InventoryTabRight::FullScreen,
            filtering: false,
            layout: InventoryLayout::Creative,
            crafting_layout: InventoryLayout::Creative,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_set_player_inventory_options_roundtrip() {
        let original = SetPlayerInventoryOptionsPacket {
            left_tab: InventoryTabLeft::RecipeConstruction,
            right_tab: InventoryTabRight::Crafting,
            filtering: true,
            layout: InventoryLayout::RecipeBook,
            crafting_layout: InventoryLayout::Survival,
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 630).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetPlayerInventoryOptionsPacket::deserialize(&mut read_buf, 630).unwrap();

        assert_eq!(decoded.left_tab, InventoryTabLeft::RecipeConstruction);
        assert_eq!(decoded.right_tab, InventoryTabRight::Crafting);
        assert!(decoded.filtering);
        assert_eq!(decoded.layout, InventoryLayout::RecipeBook);
        assert_eq!(decoded.crafting_layout, InventoryLayout::Survival);
    }

    #[test]
    fn test_survival_preset() {
        let packet = SetPlayerInventoryOptionsPacket::survival();
        assert_eq!(packet.layout, InventoryLayout::Survival);
    }

    #[test]
    fn test_creative_preset() {
        let packet = SetPlayerInventoryOptionsPacket::creative();
        assert_eq!(packet.layout, InventoryLayout::Creative);
    }
}
