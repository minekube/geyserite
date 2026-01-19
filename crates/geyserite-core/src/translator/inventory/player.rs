//! Player inventory translator utilities
//!
//! Ported from: org/geysermc/geyser/translator/inventory/PlayerInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/PlayerInventoryTranslator.java
//!
//! This module provides helper utilities for player inventory translation.
//! The main InventoryTranslator implementation is in base.rs (PlayerInventoryTranslatorImpl).

use crate::inventory::{BedrockContainerSlot, ContainerSlotType, PlayerInventory, SlotType};
use crate::session::GeyserSession;

/// Game mode values matching Java Edition
#[allow(dead_code)]
mod game_mode {
    pub const SURVIVAL: u32 = 0;
    pub const CREATIVE: u32 = 1;
    pub const ADVENTURE: u32 = 2;
    pub const SPECTATOR: u32 = 3;
}

/// Container IDs used by Bedrock for player inventory parts
pub mod container_id {
    pub const INVENTORY: u8 = 0;
    pub const ARMOR: u8 = 120;
    pub const OFFHAND: u8 = 119;
    pub const UI: u8 = 124;
}

/// Player inventory translator utilities
///
/// Provides helper methods for player inventory operations.
/// The main InventoryTranslator trait implementation is handled by
/// PlayerInventoryTranslatorImpl in base.rs.
///
/// Player inventory slot layout (Java):
/// - 0: Crafting output
/// - 1-4: Crafting input (2x2 grid)
/// - 5-8: Armor (helmet, chestplate, leggings, boots)
/// - 9-35: Main inventory
/// - 36-44: Hotbar
/// - 45: Offhand
pub struct PlayerInventoryTranslator;

impl PlayerInventoryTranslator {
    pub fn new() -> Self {
        Self
    }

    /// Get the size of the player inventory (46 slots total)
    pub fn size() -> usize {
        46
    }

    /// Get the crafting grid size (2x2 = 4 slots)
    pub fn grid_size() -> usize {
        4
    }

    /// Update the crafting grid to show/hide barriers in creative mode
    pub fn update_crafting_grid(session: &GeyserSession, inventory: &PlayerInventory) {
        use bedrock_protocol_rs::packet::{ItemData, InventorySlotPacket};

        // Crafting grid slots 1-4 map to UI slots 28-31
        for i in 1..=4 {
            let mut slot_packet = InventorySlotPacket::default();
            slot_packet.container_id = container_id::UI as u32;
            slot_packet.slot = (i + 27) as u32;

            if session.game_mode() == game_mode::CREATIVE {
                // In creative mode, show unusable space block
                slot_packet.item = Self::create_unusable_space_block(session);
            } else {
                // In survival/adventure, show actual crafting grid contents
                let item = inventory.get_item(i);
                slot_packet.item = if item.is_empty() {
                    ItemData::default()
                } else {
                    item.to_item_data()
                };
            }

            session.send_packet(&slot_packet);
        }
    }

    /// Create an unusable space block for creative mode crafting grid
    ///
    /// Java Geyser creates a barrier block with localized name/lore via NBT.
    /// See InventoryUtils.createUnusableSpaceBlock() for full implementation.
    /// Session parameter unused - block data is constant regardless of session state.
    fn create_unusable_space_block(_: &GeyserSession) -> bedrock_protocol_rs::packet::ItemData {
        // Note: Java Geyser creates a configured barrier block (config.gameplay().unusableSpaceBlock())
        // with NBT: display.Name = "geyser.inventory.unusable_item.name", display.Lore = description.
        // This fills the 2x2 crafting grid in creative mode to prevent item loss.
        // See: InventoryUtils.createUnusableSpaceBlock() in Java Geyser.
        bedrock_protocol_rs::packet::ItemData::default()
    }

    /// Convert a Bedrock container slot to a Java slot index
    pub fn bedrock_slot_to_java(container: ContainerSlotType, slot: i32) -> i32 {
        match container {
            ContainerSlotType::HotbarAndInventory | ContainerSlotType::Hotbar | ContainerSlotType::Inventory => {
                if slot >= 9 && slot <= 35 {
                    // Main inventory stays the same
                    slot
                } else if slot >= 0 && slot <= 8 {
                    // Hotbar: Bedrock 0-8 -> Java 36-44
                    slot + 36
                } else {
                    slot
                }
            }
            ContainerSlotType::Armor => {
                if slot >= 0 && slot <= 3 {
                    // Armor: Bedrock 0-3 -> Java 5-8
                    slot + 5
                } else {
                    slot
                }
            }
            ContainerSlotType::Offhand => 45,
            ContainerSlotType::CraftingInput => {
                if slot >= 28 && slot <= 31 {
                    // Crafting: Bedrock UI 28-31 -> Java 1-4
                    slot - 27
                } else {
                    slot
                }
            }
            ContainerSlotType::CreatedOutput => 0,
            _ => slot,
        }
    }

    /// Convert a Java slot to a Bedrock slot index (container-agnostic)
    pub fn java_slot_to_bedrock(slot: i32) -> i32 {
        match slot {
            0 => 0,           // Crafting output
            1..=4 => slot - 1, // Crafting input
            5..=8 => slot - 5, // Armor
            9..=35 => slot,    // Main inventory stays the same
            36..=44 => slot - 36, // Hotbar
            45 => 0,           // Offhand
            _ => slot,
        }
    }

    /// Convert a Java slot to a full Bedrock container slot
    pub fn java_slot_to_bedrock_container(slot: i32) -> BedrockContainerSlot {
        match slot {
            36..=44 => BedrockContainerSlot::new(ContainerSlotType::Hotbar, slot - 36),
            9..=35 => BedrockContainerSlot::new(ContainerSlotType::Inventory, slot),
            5..=8 => BedrockContainerSlot::new(ContainerSlotType::Armor, slot - 5),
            45 => BedrockContainerSlot::new(ContainerSlotType::Offhand, 0),
            1..=4 => BedrockContainerSlot::new(ContainerSlotType::CraftingInput, slot + 27),
            0 => BedrockContainerSlot::new(ContainerSlotType::CreatedOutput, 0),
            _ => BedrockContainerSlot::new(ContainerSlotType::Inventory, slot),
        }
    }

    /// Get the slot type for a Java slot
    pub fn get_slot_type(java_slot: i32) -> SlotType {
        match java_slot {
            0 => SlotType::Output,
            1..=4 => SlotType::CraftingGrid,
            _ => SlotType::Normal,
        }
    }
}

impl Default for PlayerInventoryTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_slot_mappings() {
        // Test hotbar mapping
        assert_eq!(
            PlayerInventoryTranslator::bedrock_slot_to_java(ContainerSlotType::Hotbar, 0),
            36
        );
        assert_eq!(
            PlayerInventoryTranslator::bedrock_slot_to_java(ContainerSlotType::Hotbar, 8),
            44
        );

        // Test inventory mapping
        assert_eq!(
            PlayerInventoryTranslator::bedrock_slot_to_java(ContainerSlotType::Inventory, 9),
            9
        );
        assert_eq!(
            PlayerInventoryTranslator::bedrock_slot_to_java(ContainerSlotType::Inventory, 35),
            35
        );

        // Test armor mapping
        assert_eq!(
            PlayerInventoryTranslator::bedrock_slot_to_java(ContainerSlotType::Armor, 0),
            5
        );
        assert_eq!(
            PlayerInventoryTranslator::bedrock_slot_to_java(ContainerSlotType::Armor, 3),
            8
        );

        // Test offhand
        assert_eq!(
            PlayerInventoryTranslator::bedrock_slot_to_java(ContainerSlotType::Offhand, 0),
            45
        );
    }

    #[test]
    fn test_java_to_bedrock_container() {
        // Hotbar
        let slot = PlayerInventoryTranslator::java_slot_to_bedrock_container(36);
        assert_eq!(slot.container, ContainerSlotType::Hotbar);
        assert_eq!(slot.slot, 0);

        // Inventory
        let slot = PlayerInventoryTranslator::java_slot_to_bedrock_container(9);
        assert_eq!(slot.container, ContainerSlotType::Inventory);
        assert_eq!(slot.slot, 9);

        // Armor
        let slot = PlayerInventoryTranslator::java_slot_to_bedrock_container(5);
        assert_eq!(slot.container, ContainerSlotType::Armor);
        assert_eq!(slot.slot, 0);

        // Offhand
        let slot = PlayerInventoryTranslator::java_slot_to_bedrock_container(45);
        assert_eq!(slot.container, ContainerSlotType::Offhand);
        assert_eq!(slot.slot, 0);

        // Crafting input
        let slot = PlayerInventoryTranslator::java_slot_to_bedrock_container(1);
        assert_eq!(slot.container, ContainerSlotType::CraftingInput);
        assert_eq!(slot.slot, 28);

        // Crafting output
        let slot = PlayerInventoryTranslator::java_slot_to_bedrock_container(0);
        assert_eq!(slot.container, ContainerSlotType::CreatedOutput);
        assert_eq!(slot.slot, 0);
    }

    #[test]
    fn test_slot_types() {
        assert_eq!(PlayerInventoryTranslator::get_slot_type(0), SlotType::Output);
        assert_eq!(PlayerInventoryTranslator::get_slot_type(1), SlotType::CraftingGrid);
        assert_eq!(PlayerInventoryTranslator::get_slot_type(4), SlotType::CraftingGrid);
        assert_eq!(PlayerInventoryTranslator::get_slot_type(5), SlotType::Normal);
        assert_eq!(PlayerInventoryTranslator::get_slot_type(36), SlotType::Normal);
    }
}
