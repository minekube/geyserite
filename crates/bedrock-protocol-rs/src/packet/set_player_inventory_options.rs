//! Set player inventory options packet
//!
//! Controls the player's inventory UI layout and tabs.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetPlayerInventoryOptionsPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SetPlayerInventoryOptionsPacket.java
//!
//! Packet ID: 307 (since v630)

use bytes::{Buf, BufMut, Bytes, BytesMut};

use super::VersionedPacket;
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
    InventoryOnly = 1,
    /// The inventory and the recipe book
    Default = 2,
    RecipeBookOnly = 3,
}

impl TryFrom<i32> for InventoryLayout {
    type Error = ProtocolError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::None),
            1 => Ok(Self::InventoryOnly),
            2 => Ok(Self::Default),
            3 => Ok(Self::RecipeBookOnly),
            _ => Err(ProtocolError::InvalidEnumValue(value)),
        }
    }
}

/// Packet ID: 307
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

impl VersionedPacket for SetPlayerInventoryOptionsPacket {
    fn packet_id() -> u32 {
        307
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_set_player_inventory_options_roundtrip() {
        let original = SetPlayerInventoryOptionsPacket {
            left_tab: InventoryTabLeft::RecipeConstruction,
            right_tab: InventoryTabRight::Crafting,
            filtering: true,
            layout: InventoryLayout::Default,
            crafting_layout: InventoryLayout::InventoryOnly,
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 630).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetPlayerInventoryOptionsPacket::deserialize(&mut read_buf, 630).unwrap();

        assert_eq!(decoded.left_tab, InventoryTabLeft::RecipeConstruction);
        assert_eq!(decoded.right_tab, InventoryTabRight::Crafting);
        assert!(decoded.filtering);
        assert_eq!(decoded.layout, InventoryLayout::Default);
        assert_eq!(decoded.crafting_layout, InventoryLayout::InventoryOnly);
    }
}
