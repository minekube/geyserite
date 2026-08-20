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
    /// TODO: step 1 is only PARTIALLY implemented - see [`can_use_real_block`] for the
    /// exact scope (ender_chest/barrel reuse only; plain chests always fall through to
    /// the fake-block path below). Steps 2-3 (double-chest check, adjacent-chest
    /// merge-avoidance) are NOT implemented for plain `minecraft:chest` blocks - this
    /// still matches Java's fallback path only for that one block type. Java's real logic
    /// lives in `SingleChestInventoryTranslator#prepareInventory`
    /// (`isValidBlock`/adjacency check against `Properties.CHEST_TYPE` and
    /// `Properties.HORIZONTAL_FACING`). As of Geyser commit `b4e95b921`
    /// ("Support: Bedrock version 26.0"), the merge-avoidance check (step 3) is
    /// unconditional for all currently-supported versions (previously gated
    /// behind `GameProtocol.is1_21_110orHigher`, which was removed as dead code
    /// once 1.21.110 became the effective floor) - so when this gets implemented,
    /// no version gate is needed, just the always-on check.
    ///
    /// Both steps 2 and 3 need `BlockState.getValue(Properties.CHEST_TYPE)` /
    /// `getValue(Properties.HORIZONTAL_FACING)` - i.e. a generic per-Java-block-state
    /// property decoder keyed off a raw Java block state ID, which does not exist in this
    /// port (see `crate::level::block::chest_block::BlockState::get_chest_type` and
    /// `BlockRegistries::lectern_has_book`'s doc comment in `registry/block.rs` for the
    /// same gap elsewhere, and `registry/populator/block.rs` for where such ad-hoc
    /// single-property derivations are added when needed - out of scope here since it
    /// lives outside `translator/inventory/chest/`).
    pub fn prepare_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) -> bool {
        use bedrock_protocol_rs::packet::UpdateBlockPacket;

        tracing::debug!(
            "Preparing single chest inventory: java_id={}, size={}",
            inventory.java_id(),
            self.size()
        );

        // Step 1 (partial): try to reuse a real ender_chest/barrel block the player just
        // interacted with, avoiding the need for a fake block entirely. See
        // `can_use_real_block`'s doc comment for exactly what this does and does not cover.
        if can_use_real_block(session, inventory) {
            tracing::debug!(
                "Reusing real block at {:?} for '{}'",
                inventory.holder_position(),
                inventory.title()
            );
            return true;
        }

        // Fallback: find an available world space for the fake block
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
        send_custom_name(session, position, inventory.title());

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

/// Check whether the player's last block-interaction position is still close to their
/// current position.
///
/// Ported from: `BlockInventoryHolder#checkInteractionPosition` - guards against selecting
/// a block to hold the inventory that's wildly out of range (e.g. a virtual inventory the
/// player is opening that has nothing to do with a block they clicked a while ago).
fn check_interaction_position(session: &GeyserSession) -> bool {
    let last = session.last_interaction_player_position();
    let current = session.player_entity().base().position();
    is_within_interaction_range((current.x, current.y, current.z), last)
}

/// Pure distance check backing [`check_interaction_position`], split out so it's testable
/// without a full `GeyserSession`.
///
/// Mirrors `Vector3d#distance` compared against `BlockInventoryHolder#checkInteractionPosition`'s
/// `< 2` threshold.
fn is_within_interaction_range(current: (f32, f32, f32), last: (f32, f32, f32)) -> bool {
    let dx = current.0 - last.0;
    let dy = current.1 - last.1;
    let dz = current.2 - last.2;
    ((dx * dx + dy * dy + dz * dz) as f64).sqrt() < 2.0
}

/// Try to reuse a real block the player just interacted with as this inventory's holder,
/// instead of spawning a fake block.
///
/// Ported from: `BlockInventoryHolder#canUseRealBlock` and the anonymous
/// `BlockInventoryHolder#isValidBlock` override in
/// `SingleChestInventoryTranslator`'s Java constructor.
///
/// Only the `ender_chest`/`barrel` branch of Java's `isValidBlock` is implemented - Java
/// returns valid unconditionally for those two block types ("Can't have double ender chests
/// or barrels"), which needs no block-state property inspection at all. The plain-chest
/// branch (double-chest / adjacent-chest merge-avoidance, via
/// `Properties.CHEST_TYPE`/`Properties.HORIZONTAL_FACING`) is NOT implemented - see
/// `prepare_inventory`'s doc comment for why (no per-Java-block-state property decoder
/// exists in this port yet).
///
/// Also not ported: Java's `CUSTOM_BLOCK_STATE_OVERRIDES` guard, which skips real-block
/// reuse if the player has a custom-block resource-pack override active at this position.
/// That registry (`registry/populator/custom_block_registry_populator.rs`) has no
/// accessible query API in this port yet, and populating one is out of scope for this file.
fn can_use_real_block(session: &GeyserSession, inventory: &mut Inventory) -> bool {
    if !check_interaction_position(session) {
        return false;
    }

    let pos = session.last_interaction_block_position();
    let java_id = session.chunk_cache().read().get_block_at(pos.0, pos.1, pos.2);

    let identifier = match session
        .block_mappings()
        .and_then(|m| m.get_by_java_id(java_id).map(|b| b.identifier.clone()))
    {
        Some(identifier) => identifier,
        None => return false,
    };

    if !is_reusable_block_identifier(&identifier) {
        // Plain chests (and anything that isn't a chest/barrel/ender_chest at all) fall
        // through to the fake-block fallback - see `prepare_inventory`'s doc comment.
        return false;
    }

    inventory.set_holder_position(pos);
    inventory.set_using_real_block(true);
    send_custom_name(session, pos, inventory.title());

    true
}

/// Pure identity check backing [`can_use_real_block`]'s block-identity branch, split out so
/// it's testable without a full `GeyserSession`.
///
/// Matches Java's `isValidBlock`'s `blockState.is(Blocks.ENDER_CHEST) ||
/// blockState.is(Blocks.BARREL)` - an exact identifier match, deliberately NOT the
/// substring match `BlockMappings::get_chest_bedrock_runtime_id` uses elsewhere in this
/// file (which would incorrectly also match `minecraft:trapped_chest`).
fn is_reusable_block_identifier(identifier: &str) -> bool {
    identifier == "minecraft:ender_chest" || identifier == "minecraft:barrel"
}

/// Send a `BlockEntityDataPacket` giving the holder block a custom name matching the
/// inventory's title.
///
/// Ported from: `BlockInventoryHolder#setCustomName`
fn send_custom_name(session: &GeyserSession, position: (i32, i32, i32), title: &str) {
    use bedrock_protocol_rs::packet::{BlockEntityDataPacket, BlockPosition};
    use std::collections::HashMap;

    let mut nbt_data: HashMap<String, nbtx::Value> = HashMap::new();
    nbt_data.insert("x".to_string(), nbtx::Value::Int(position.0));
    nbt_data.insert("y".to_string(), nbtx::Value::Int(position.1));
    nbt_data.insert("z".to_string(), nbtx::Value::Int(position.2));
    nbt_data.insert("CustomName".to_string(), nbtx::Value::String(title.to_string()));

    let compound = nbtx::Value::Compound(nbt_data);
    if let Ok(nbt_bytes) = nbtx::to_net_bytes(&compound) {
        let entity_packet = BlockEntityDataPacket {
            block_position: BlockPosition::new(position.0, position.1 as u32, position.2),
            data: nbt_bytes,
        };
        session.send_packet(&entity_packet);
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

    #[test]
    fn test_reusable_block_identifier_ender_chest_and_barrel() {
        assert!(is_reusable_block_identifier("minecraft:ender_chest"));
        assert!(is_reusable_block_identifier("minecraft:barrel"));
    }

    #[test]
    fn test_reusable_block_identifier_rejects_plain_and_trapped_chest() {
        // Plain chests fall through to the fake-block fallback until the merge-check
        // (double-chest / adjacent-chest) logic can be ported - see this module's TODOs.
        assert!(!is_reusable_block_identifier("minecraft:chest"));
        // Must be an exact match, not a substring match (unlike
        // `BlockMappings::get_chest_bedrock_runtime_id`'s `.contains("chest")`).
        assert!(!is_reusable_block_identifier("minecraft:trapped_chest"));
        assert!(!is_reusable_block_identifier("minecraft:stone"));
    }

    #[test]
    fn test_within_interaction_range_close_position() {
        assert!(is_within_interaction_range((10.0, 64.0, 10.0), (10.5, 64.0, 10.0)));
        assert!(is_within_interaction_range((0.0, 0.0, 0.0), (0.0, 0.0, 0.0)));
    }

    #[test]
    fn test_within_interaction_range_far_position() {
        // Player has moved far from where they interacted with the block - this could be
        // a virtual inventory unrelated to that earlier interaction.
        assert!(!is_within_interaction_range((10.0, 64.0, 10.0), (20.0, 64.0, 10.0)));
    }
}
