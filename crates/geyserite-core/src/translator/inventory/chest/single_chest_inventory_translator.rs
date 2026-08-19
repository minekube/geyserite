//! Single chest inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/chest/SingleChestInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/chest/SingleChestInventoryTranslator.java

use crate::inventory::{ContainerSlotType, Generic9X3Container, Inventory};
use crate::session::GeyserSession;
use bedrock_protocol_rs::packet::{ContainerClosePacket, ContainerOpenPacket, ContainerType};

/// Size of a single chest inventory
pub const SINGLE_CHEST_SIZE: usize = 27;

/// Translator for single chest inventories (27 slots)
///
/// This translator handles opening and closing single chest inventories
/// on the Bedrock client. It creates a virtual chest block if a real one
/// is not available at the interaction location.
///
/// The translation process:
/// 1. `prepare_inventory` - Creates virtual chest block or uses real one
/// 2. `open_inventory` - Sends ContainerOpenPacket with CONTAINER type
/// 3. `close_inventory` - Sends ContainerClosePacket and restores block
///
/// For barrels and ender chests, the same translator is used but with
/// different block types.
pub struct SingleChestInventoryTranslator {
    /// The inventory size
    size: usize,
    /// The padded size for chest inventory updates
    padded_size: usize,
}

impl SingleChestInventoryTranslator {
    /// Create a new single chest translator
    ///
    /// # Arguments
    /// * `size` - The inventory size (typically 27 for single chest)
    pub fn new(size: usize) -> Self {
        Self {
            size,
            padded_size: SINGLE_CHEST_SIZE,
        }
    }

    /// Create a standard 27-slot single chest translator
    pub fn standard() -> Self {
        Self::new(SINGLE_CHEST_SIZE)
    }

    /// Get the inventory size
    pub fn size(&self) -> usize {
        self.size
    }

    /// Get the padded size for inventory updates
    pub fn padded_size(&self) -> usize {
        self.padded_size
    }

    /// Prepare the inventory for display.
    ///
    /// For single chests, this:
    /// 1. Checks if a real chest/barrel/ender chest exists at last interaction position
    /// 2. Validates that the chest is not part of a double chest
    /// 3. For 1.21.110+, checks for adjacent chests that might be merged client-side
    /// 4. If no valid real block, finds available world space for a virtual block
    /// 5. Sends UpdateBlockPacket with chest block state
    /// 6. Sends BlockEntityDataPacket with custom name
    ///
    /// Returns true if preparation was successful.
    ///
    /// TODO: steps 1-3 (real-block reuse, double-chest check, adjacent-chest
    /// merge-avoidance) are NOT implemented below - this always creates a fake
    /// block at an available world position, matching Java's fallback path only.
    /// Java's real logic lives in `SingleChestInventoryTranslator#prepareInventory`
    /// (`isValidBlock`/adjacency check against `Properties.CHEST_TYPE` and
    /// `Properties.HORIZONTAL_FACING`). As of Geyser commit `b4e95b921`
    /// ("Support: Bedrock version 26.0"), the merge-avoidance check (step 3) is
    /// unconditional for all currently-supported versions (previously gated
    /// behind `GameProtocol.is1_21_110orHigher`, which was removed as dead code
    /// once 1.21.110 became the effective floor) - so when this gets implemented,
    /// no version gate is needed, just the always-on check.
    pub fn prepare_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) -> bool {
        use bedrock_protocol_rs::packet::{BlockEntityDataPacket, BlockPosition, UpdateBlockPacket};
        use std::collections::HashMap;

        tracing::debug!(
            "Preparing single chest inventory: java_id={}, size={}",
            inventory.java_id(),
            self.size()
        );

        // Find an available world space for the fake block
        let position = match find_available_world_space(session) {
            Some(pos) => pos,
            None => {
                tracing::warn!("Could not find available world space for chest inventory");
                return false;
            }
        };

        // Get the chest block runtime ID from session block mappings
        // Default to 0 (air) which will use the fallback chest definition
        let block_runtime_id = session
            .block_mappings()
            .and_then(|m| m.get_chest_bedrock_runtime_id())
            .unwrap_or(0);

        // Send the fake block to the client
        let block_packet = UpdateBlockPacket::with_flag_all_priority(
            position.0,
            position.1,
            position.2,
            block_runtime_id,
        );
        session.send_packet(&block_packet);

        // Send custom name for the block
        let mut nbt_data: HashMap<String, nbtx::Value> = HashMap::new();
        nbt_data.insert("x".to_string(), nbtx::Value::Int(position.0));
        nbt_data.insert("y".to_string(), nbtx::Value::Int(position.1));
        nbt_data.insert("z".to_string(), nbtx::Value::Int(position.2));
        nbt_data.insert(
            "CustomName".to_string(),
            nbtx::Value::String(inventory.title().to_string()),
        );

        let compound = nbtx::Value::Compound(nbt_data);
        if let Ok(nbt_bytes) = nbtx::to_net_bytes(&compound) {
            let entity_packet = BlockEntityDataPacket {
                block_position: BlockPosition::new(position.0, position.1 as u32, position.2),
                data: nbt_bytes,
            };
            session.send_packet(&entity_packet);
        }

        // Store the position in the inventory
        inventory.set_holder_position(position);
        inventory.set_using_real_block(false);

        tracing::debug!(
            "Prepared fake chest block at {:?} for '{}'",
            position,
            inventory.title()
        );

        true
    }

    /// Open the inventory on the Bedrock client.
    ///
    /// Sends ContainerOpenPacket with:
    /// - id: container's bedrock ID
    /// - type: ContainerType::CONTAINER
    /// - position: holder position (virtual or real block)
    /// - uniqueEntityId: holder entity ID (0 for blocks)
    pub fn open_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) {
        let pos = inventory.holder_position();

        // Send ContainerOpenPacket
        let packet = ContainerOpenPacket::for_block(
            inventory.bedrock_id() as i8,
            ContainerType::Container,
            pos.0,
            pos.1,
            pos.2,
        );
        session.send_packet(&packet);

        inventory.set_displayed(true);

        tracing::debug!(
            "Opened single chest inventory {} at {:?}",
            inventory.bedrock_id(),
            pos
        );
    }

    /// Close the inventory on the Bedrock client.
    ///
    /// Sends ContainerClosePacket if displayed, then restores any virtual
    /// blocks to their original state via UpdateBlockPacket.
    ///
    /// # Arguments
    /// * `session` - The Geyser session
    /// * `inventory` - The inventory being closed
    /// * `force` - Whether to force close even if not displayed
    pub fn close_inventory(
        &self,
        session: &GeyserSession,
        inventory: &mut Inventory,
        force: bool,
    ) {
        // Send ContainerClosePacket if displayed or forced
        if force || inventory.is_displayed() {
            let packet = ContainerClosePacket::server_close(inventory.bedrock_id() as i8);
            session.send_packet(&packet);
        }

        // Reset fake block if we placed one
        if !inventory.is_using_real_block() {
            let pos = inventory.holder_position();
            if pos != (0, 0, 0) {
                reset_block_at(session, pos);
                tracing::debug!("Reset fake chest block at {:?}", pos);
            }
        }

        inventory.set_displayed(false);

        tracing::debug!("Closed single chest inventory {}", inventory.bedrock_id());
    }

    /// Get the slot type for container slots
    ///
    /// Overridden to return BARREL for barrel containers.
    pub fn slot_type(&self, container: &Generic9X3Container) -> ContainerSlotType {
        if container.is_barrel() {
            ContainerSlotType::Barrel
        } else {
            ContainerSlotType::LevelEntity
        }
    }

    /// Check if this item placement should be rejected
    ///
    /// Rejects placements in the unusable inventory space (slots >= size in padded chests)
    pub fn should_reject_item_place(
        &self,
        container: &Generic9X3Container,
        source_container: ContainerSlotType,
        source_slot: i32,
        dest_container: ContainerSlotType,
        dest_slot: i32,
    ) -> bool {
        let slot_type = self.slot_type(container);
        let size = self.size() as i32;

        // Reject any item placements that occur in the unusable inventory space
        if source_container == slot_type && source_slot >= size {
            return true;
        }
        dest_container == slot_type && dest_slot >= size
    }

    /// Whether this inventory requires an opening delay
    ///
    /// Returns true if not using a real block (virtual inventories need delay)
    pub fn requires_opening_delay(&self, inventory: &Inventory) -> bool {
        !inventory.is_using_real_block()
    }

    /// Create a new Generic9X3Container for this translator
    pub fn create_inventory(
        &self,
        name: String,
        window_id: i32,
        container_type: crate::inventory::ContainerType,
    ) -> Generic9X3Container {
        Generic9X3Container::new(window_id, name, container_type)
    }
}

impl Default for SingleChestInventoryTranslator {
    fn default() -> Self {
        Self::standard()
    }
}

/// Find an available world space for a fake block
///
/// Tries to place above the player first, then below.
/// Returns None if no suitable position is found.
fn find_available_world_space(session: &GeyserSession) -> Option<(i32, i32, i32)> {
    let player_pos = session.player_entity().base().position();
    let player_x = player_pos.x as i32;
    let player_y = player_pos.y as i32;
    let player_z = player_pos.z as i32;

    // Get dimension bounds
    let dimension = session.bedrock_dimension();
    let (min_y, max_y) = match dimension {
        0 => (0, 255),   // Overworld (old)
        1 => (0, 127),   // Nether
        2 => (0, 255),   // End
        _ => (-64, 319), // Modern overworld with extended height
    };

    // Try above player first
    let above_y = player_y + 3;
    if above_y >= min_y && above_y < max_y && can_use_world_space(session, player_x, above_y, player_z) {
        return Some((player_x, above_y, player_z));
    }

    // Try below player
    let below_y = player_y - 4;
    if below_y >= min_y && below_y < max_y && can_use_world_space(session, player_x, below_y, player_z) {
        return Some((player_x, below_y, player_z));
    }

    None
}

/// Check if a position can be used for a fake block
///
/// Avoids positions with block entities since they need complex restoration.
fn can_use_world_space(session: &GeyserSession, x: i32, y: i32, z: i32) -> bool {
    let chunk_cache = session.chunk_cache().read();
    let block_state = chunk_cache.get_block_at(x, y, z);
    // Simple check - if block state is 0 (air) it's safe
    block_state == 0
}

/// Reset the block at the given position back to its original state
fn reset_block_at(session: &GeyserSession, pos: (i32, i32, i32)) {
    use bedrock_protocol_rs::packet::UpdateBlockPacket;

    // Get the real block from chunk cache
    let real_block = {
        let chunk_cache = session.chunk_cache().read();
        chunk_cache.get_block_at(pos.0, pos.1, pos.2)
    };

    // Convert Java block state to Bedrock runtime ID
    let bedrock_runtime_id: u32 = if real_block == 0 {
        0 // Air
    } else {
        crate::registry::BlockRegistries::get_default_mappings()
            .map(|mappings| {
                mappings
                    .get_by_java_id(real_block)
                    .map(|m| m.bedrock_runtime_id as u32)
                    .unwrap_or(0)
            })
            .unwrap_or(0)
    };

    let packet = UpdateBlockPacket::with_flag_all_priority(pos.0, pos.1, pos.2, bedrock_runtime_id);
    session.send_packet(&packet);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_single_chest_creation() {
        let translator = SingleChestInventoryTranslator::standard();
        assert_eq!(translator.size(), 27);
        assert_eq!(translator.padded_size(), 27);
    }

    #[test]
    fn test_slot_type_default() {
        let container =
            Generic9X3Container::new(1, "Test".to_string(), crate::inventory::ContainerType::Generic9x3);
        let translator = SingleChestInventoryTranslator::standard();
        assert_eq!(
            translator.slot_type(&container),
            ContainerSlotType::LevelEntity
        );
    }

    #[test]
    fn test_slot_type_barrel() {
        let mut container = Generic9X3Container::new(
            1,
            "Barrel".to_string(),
            crate::inventory::ContainerType::Generic9x3,
        );
        container.set_is_barrel(true);
        let translator = SingleChestInventoryTranslator::standard();
        assert_eq!(translator.slot_type(&container), ContainerSlotType::Barrel);
    }

    #[test]
    fn test_item_place_rejection() {
        let container =
            Generic9X3Container::new(1, "Test".to_string(), crate::inventory::ContainerType::Generic9x3);
        let translator = SingleChestInventoryTranslator::standard();

        // Valid slot (within size)
        assert!(!translator.should_reject_item_place(
            &container,
            ContainerSlotType::LevelEntity,
            0,
            ContainerSlotType::Inventory,
            0
        ));

        // Invalid slot (at or beyond size)
        assert!(translator.should_reject_item_place(
            &container,
            ContainerSlotType::LevelEntity,
            27,
            ContainerSlotType::Inventory,
            0
        ));
    }
}
