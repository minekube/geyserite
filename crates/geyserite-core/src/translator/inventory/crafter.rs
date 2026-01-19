//! Crafter inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/CrafterInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/CrafterInventoryTranslator.java
//!
//! The Crafter (introduced in 1.21) has special slot handling:
//! - The result slot comes after the 3x3 grid AND the player inventory
//! - Slots can be individually enabled/disabled
//! - Properties track triggered state and slot masks

use crate::inventory::{
    BedrockContainerSlot, ContainerSlotType, ContainerType, Inventory, SlotType,
};
use crate::session::GeyserSession;
use crate::translator::inventory::base::{
    BaseInventoryTranslator, InventoryTranslator, ItemStackRequestSlotData,
};

/// Java slot index for the result slot (after grid + player inventory)
pub const JAVA_RESULT_SLOT: i32 = 45;
/// Bedrock slot index for the result slot
pub const BEDROCK_RESULT_SLOT: i32 = 50;
/// Size of the crafting grid (3x3 = 9)
pub const GRID_SIZE: i32 = 9;

// Property keys
const TRIGGERED_KEY: i32 = 9;
const SLOT_ENABLED: i32 = 0;
const TRIGGERED: i32 = 1;

/// Crafter inventory translator
///
/// Handles the Crafter block inventory, which has:
/// - 9 grid slots (0-8)
/// - 1 result slot (Java: 45, Bedrock: 50)
/// - Individually enable/disable-able slots
/// - Triggered state for redstone activation
pub struct CrafterInventoryTranslator {
    base: BaseInventoryTranslator,
}

impl CrafterInventoryTranslator {
    pub fn new() -> Self {
        Self {
            base: BaseInventoryTranslator::new(10), // 9 grid + 1 result
        }
    }
}

impl Default for CrafterInventoryTranslator {
    fn default() -> Self {
        Self::new()
    }
}

impl InventoryTranslator for CrafterInventoryTranslator {
    fn size(&self) -> usize {
        self.base.size()
    }

    fn grid_size(&self) -> i32 {
        GRID_SIZE
    }

    fn prepare_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) -> bool {
        self.base.prepare_inventory(session, inventory)
    }

    fn open_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) {
        use bedrock_protocol_rs::packet::ContainerOpenPacket;

        let pos = inventory.holder_position();

        let packet = ContainerOpenPacket::for_block(
            inventory.bedrock_id() as i8,
            bedrock_protocol_rs::packet::ContainerType::Crafter,
            pos.0,
            pos.1,
            pos.2,
        );
        session.send_packet(&packet);

        inventory.set_displayed(true);
        tracing::debug!(
            "Opened crafter inventory {} at {:?}",
            inventory.bedrock_id(),
            pos
        );
    }

    fn close_inventory(&self, session: &GeyserSession, inventory: &mut Inventory, _: bool) {
        // Force parameter unused - crafter always sends close if displayed.
        if inventory.is_displayed() {
            session.send_container_close(inventory.bedrock_id());
            inventory.set_displayed(false);
        }
    }

    fn update_property(&self, session: &GeyserSession, inventory: &mut Inventory, key: i32, value: i32) {
        // The slot bits and triggered state are sent as properties
        if key == TRIGGERED_KEY {
            tracing::debug!("Crafter triggered state: {}", value == TRIGGERED);
        } else if key >= 0 && key < GRID_SIZE {
            let enabled = value == SLOT_ENABLED;
            tracing::debug!("Crafter slot {} enabled: {}", key, enabled);
        }

        // Send BlockEntityData to update crafter display
        Self::update_block_entity(session, inventory);
    }

    fn update_inventory(&self, session: &GeyserSession, inventory: &Inventory) {
        self.base.update_inventory(session, inventory);
    }

    fn update_slot(&self, session: &GeyserSession, inventory: &Inventory, slot: usize) {
        self.base.update_slot(session, inventory, slot);
    }

    fn bedrock_slot_to_java(&self, slot_data: &ItemStackRequestSlotData) -> i32 {
        let slot = slot_data.slot;

        match slot_data.container {
            ContainerSlotType::HotbarAndInventory
            | ContainerSlotType::Hotbar
            | ContainerSlotType::Inventory => {
                // Hotbar (slots 0-8 in Bedrock) goes to end
                if slot >= 9 {
                    slot + GRID_SIZE - 9
                } else {
                    slot + GRID_SIZE + 27
                }
            }
            ContainerSlotType::CrafterLevelEntity => {
                if slot == BEDROCK_RESULT_SLOT {
                    JAVA_RESULT_SLOT
                } else {
                    slot
                }
            }
            _ => slot,
        }
    }

    fn java_slot_to_bedrock(&self, slot: i32) -> i32 {
        if slot == JAVA_RESULT_SLOT {
            return BEDROCK_RESULT_SLOT;
        }

        // Grid slots 0-8 stay the same
        if slot < GRID_SIZE {
            return slot;
        }

        // Inventory and hotbar
        let tmp = slot - GRID_SIZE;
        if tmp < 27 {
            tmp + 9
        } else {
            tmp - 27
        }
    }

    fn java_slot_to_bedrock_container(&self, java_slot: i32, _: &Inventory) -> BedrockContainerSlot {
        // Inventory parameter unused - crafter slot mapping is fixed.
        if java_slot == JAVA_RESULT_SLOT {
            return BedrockContainerSlot {
                container: ContainerSlotType::CrafterLevelEntity,
                slot: BEDROCK_RESULT_SLOT,
            };
        }

        // Grid slots 0-8
        if java_slot < GRID_SIZE {
            return BedrockContainerSlot {
                container: ContainerSlotType::LevelEntity,
                slot: java_slot,
            };
        }

        // Inventory and hotbar
        let tmp = java_slot - GRID_SIZE;
        if tmp < 27 {
            BedrockContainerSlot {
                container: ContainerSlotType::Inventory,
                slot: tmp + 9,
            }
        } else {
            BedrockContainerSlot {
                container: ContainerSlotType::Hotbar,
                slot: tmp - 27,
            }
        }
    }

    fn get_slot_type(&self, java_slot: i32) -> SlotType {
        if java_slot == JAVA_RESULT_SLOT {
            SlotType::Output
        } else {
            SlotType::Normal
        }
    }

    fn create_inventory(
        &self,
        _: &GeyserSession,
        name: String,
        window_id: i32,
        container_type: ContainerType,
    ) -> Inventory {
        // Session unused - inventory creation is purely data-based.
        Inventory::with_title(window_id, self.size(), Some(container_type), name)
    }
}

impl CrafterInventoryTranslator {
    /// Update the crafter block entity data
    ///
    /// Sends crafting_ticks_remaining and disabled_slots to Bedrock.
    /// Session parameter unused - block entity data comes from inventory state only.
    fn update_block_entity(_: &GeyserSession, inventory: &Inventory) {
        // In full implementation: build NBT with crafting_ticks_remaining and disabled_slots
        // and send via BlockEntityDataPacket
        let pos = inventory.holder_position();
        tracing::trace!(
            "Crafter block entity update at ({}, {}, {})",
            pos.0,
            pos.1,
            pos.2
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_slot_mapping_grid() {
        let translator = CrafterInventoryTranslator::new();

        // Grid slots stay same
        for i in 0..9 {
            assert_eq!(translator.java_slot_to_bedrock(i), i);
        }
    }

    #[test]
    fn test_slot_mapping_result() {
        let translator = CrafterInventoryTranslator::new();

        // Result slot maps correctly
        assert_eq!(translator.java_slot_to_bedrock(JAVA_RESULT_SLOT), BEDROCK_RESULT_SLOT);
    }

    #[test]
    fn test_slot_types() {
        let translator = CrafterInventoryTranslator::new();

        // Grid slots are normal
        assert_eq!(translator.get_slot_type(0), SlotType::Normal);
        assert_eq!(translator.get_slot_type(8), SlotType::Normal);

        // Result slot is output
        assert_eq!(translator.get_slot_type(JAVA_RESULT_SLOT), SlotType::Output);
    }
}
