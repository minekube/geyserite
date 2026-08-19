//! Bedrock inventory transaction translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockInventoryTransactionTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockInventoryTransactionTranslator.java
//!
//! Handles inventory transactions from Bedrock clients.
//! This is the legacy inventory system - newer clients use ItemStackRequest.
//!
//! KNOWN GAP: `ItemUseAction::ClickBlock` here forwards straight to
//! `use_item_on` without porting Java's anti-cheat validation that guards
//! block placement/interaction: `isIncorrectHeldItem`, `isGodBridging`,
//! click-distance checks, `canInteractWithBlock`, and the world border
//! checks (`WorldBorder.isInsideBorderBoundaries`) - each of which calls
//! `BlockUtils.restoreCorrectBlock`/`restoreCorrectBlockAndItem` to visually
//! roll back the client's speculative placement. Neither
//! `BlockUtils.restoreCorrectBlock` nor this validation exists in the Rust
//! port yet (pre-existing gap, not introduced by any single upstream commit).
//! Upstream commit cb3e60fa3 (world border shrink/grow fix, ported in
//! b3cb9ffb9..53a0ed514 batch) extended `restoreCorrectBlock` with a hotbar
//! `slot` parameter for `PlayerInventoryHolder.updateSlot` - that change is
//! also not applicable until the base function is ported. See
//! `BedrockInventoryTransactionTranslator.java` (translate ItemUse/ClickBlock
//! branch) for the full validation to port.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Transaction type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionType {
    /// Normal inventory transaction
    Normal,
    /// Mismatch (client requesting resync)
    Mismatch,
    /// Item use (using an item)
    ItemUse,
    /// Item use on entity (using item on entity)
    ItemUseOnEntity,
    /// Item release (bow, crossbow, etc.)
    ItemRelease,
}

/// Item use action
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemUseAction {
    /// Click on block
    ClickBlock,
    /// Click in air
    ClickAir,
    /// Break block
    BreakBlock,
}

/// Item use on entity action
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemUseOnEntityAction {
    /// Interact with entity
    Interact,
    /// Attack entity
    Attack,
}

/// Item release action
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemReleaseAction {
    /// Release item (bow/crossbow)
    Release,
    /// Consume item (food, potion)
    Consume,
}

/// Inventory source type constants
pub mod inventory_source {
    /// Container source (player inventory, chest, etc.)
    pub const CONTAINER: i32 = 0;
    /// Global source
    pub const GLOBAL: i32 = 1;
    /// World interaction (drop, pickup)
    pub const WORLD_INTERACTION: i32 = 2;
    /// Creative mode
    pub const CREATIVE: i32 = 3;
    /// Crafting grid/result
    pub const CRAFTING_RESULT: i32 = 100;
    /// Anvil output
    pub const ANVIL_OUTPUT: i32 = 101;
}

/// Inventory source flags (for WORLD_INTERACTION)
pub mod inventory_flag {
    /// No flags
    pub const NONE: u32 = 0;
    /// Drop item flag
    pub const DROP_ITEM: u32 = 1;
}

/// Transaction action
#[derive(Debug, Clone)]
pub struct TransactionAction {
    /// Source type
    pub source_type: i32,
    /// Window ID
    pub window_id: i32,
    /// Source flags
    pub source_flags: u32,
    /// Slot
    pub slot: u32,
    /// Old item
    pub old_item: Option<TransactionItem>,
    /// New item
    pub new_item: Option<TransactionItem>,
}

/// Transaction item
#[derive(Debug, Clone)]
pub struct TransactionItem {
    /// Network ID
    pub network_id: i32,
    /// Count
    pub count: u32,
    /// Aux value (damage/data)
    pub aux: u32,
    /// Block runtime ID
    pub block_runtime_id: u32,
}

/// Bedrock inventory transaction packet
#[derive(Debug, Clone)]
pub struct ServerboundInventoryTransactionPacket {
    /// Legacy request ID (for older clients)
    pub legacy_request_id: i32,
    /// Transaction type
    pub transaction_type: TransactionType,
    /// Has network IDs (v407+)
    pub has_network_ids: bool,
    /// Transaction actions
    pub actions: Vec<TransactionAction>,
    /// Item use data (for ItemUse transactions)
    pub item_use_data: Option<ItemUseData>,
    /// Item use on entity data
    pub item_use_on_entity_data: Option<ItemUseOnEntityData>,
    /// Item release data
    pub item_release_data: Option<ItemReleaseData>,
}

/// Item use data
#[derive(Debug, Clone)]
pub struct ItemUseData {
    /// Action
    pub action: ItemUseAction,
    /// Block position
    pub block_position: (i32, i32, i32),
    /// Block face
    pub block_face: i32,
    /// Hotbar slot
    pub hotbar_slot: i32,
    /// Held item
    pub held_item: Option<TransactionItem>,
    /// Player position
    pub player_position: (f32, f32, f32),
    /// Click position (relative to block)
    pub click_position: (f32, f32, f32),
    /// Block runtime ID
    pub block_runtime_id: u32,
    /// Client prediction (1.21+)
    pub client_prediction: i32,
}

/// Item use on entity data
#[derive(Debug, Clone)]
pub struct ItemUseOnEntityData {
    /// Entity runtime ID
    pub entity_runtime_id: u64,
    /// Action type
    pub action: ItemUseOnEntityAction,
    /// Hotbar slot
    pub hotbar_slot: i32,
    /// Held item
    pub held_item: Option<TransactionItem>,
    /// Player position
    pub player_position: (f32, f32, f32),
    /// Click position (on entity)
    pub click_position: (f32, f32, f32),
}

/// Item release data
#[derive(Debug, Clone)]
pub struct ItemReleaseData {
    /// Action type
    pub action: ItemReleaseAction,
    /// Hotbar slot
    pub hotbar_slot: i32,
    /// Held item
    pub held_item: Option<TransactionItem>,
    /// Head position
    pub head_position: (f32, f32, f32),
}

/// Translator for Bedrock inventory transaction packets
pub struct BedrockInventoryTransactionTranslator;

impl PacketTranslator<ServerboundInventoryTransactionPacket>
    for BedrockInventoryTransactionTranslator
{
    fn translate(&self, session: &GeyserSession, packet: ServerboundInventoryTransactionPacket) {
        use geyserite_protocol_java::packets::serverbound::{Direction, Hand, InteractAction};

        match packet.transaction_type {
            TransactionType::Normal => {
                // Normal inventory transactions are handled by ItemStackRequest on modern clients
                // For legacy clients, this would process inventory slot changes
                tracing::trace!("Normal inventory transaction: {} actions", packet.actions.len());

                // Handle drop item from hotbar
                if packet.actions.len() == 2 {
                    let world_action = &packet.actions[0];
                    let container_action = &packet.actions[1];

                    if world_action.source_type == inventory_source::WORLD_INTERACTION
                        && world_action.source_flags == inventory_flag::DROP_ITEM
                    {
                        // Determine if dropping full stack or single item
                        let drop_count = world_action.new_item.as_ref().map(|i| i.count).unwrap_or(0);
                        let drop_all = drop_count > 1;

                        // Get the hotbar slot being dropped from
                        let held_slot = session.player_inventory().read().held_item_slot();
                        let drop_slot = container_action.slot as usize;

                        if held_slot != drop_slot {
                            // Dropping from non-selected hotbar slot requires container click workaround
                            // This sends a ServerboundContainerClickPacket with DROP action
                            tracing::debug!(
                                "Drop from non-held slot {} (held={}), count={}",
                                drop_slot,
                                held_slot,
                                drop_count
                            );
                            session.drop_item_from_slot(drop_slot, drop_all);
                        } else {
                            // Dropping from currently held slot - use PlayerAction
                            // Check if we have an item in hand
                            if session.player_inventory().read().item_in_hand().is_empty() {
                                tracing::trace!("Tried to drop empty hand, ignoring");
                                return;
                            }

                            // Send DROP_ITEM or DROP_ITEM_STACK action to Java server
                            tracing::debug!(
                                "Drop item from held slot requested, drop_all={}",
                                drop_all
                            );
                            session.drop_held_item(drop_all);
                        }
                    }
                }
            }
            TransactionType::Mismatch => {
                // Client is out of sync. The Java implementation of Geyser simply ignores
                // mismatch packets (does nothing / break). The client-server synchronization
                // is handled through other mechanisms like slot updates and full inventory sends.
                tracing::trace!("Inventory mismatch packet received (no action needed)");
            }
            TransactionType::ItemUse => {
                if let Some(data) = &packet.item_use_data {
                    match data.action {
                        ItemUseAction::ClickBlock => {
                            // Place block or interact with block
                            // Convert Bedrock block face (0-5) to Java direction
                            let face = match data.block_face {
                                0 => Direction::Down,
                                1 => Direction::Up,
                                2 => Direction::North,
                                3 => Direction::South,
                                4 => Direction::West,
                                5 => Direction::East,
                                _ => Direction::Up,
                            };

                            // Send UseItemOnPacket to Java server
                            session.use_item_on(
                                Hand::MainHand,
                                data.block_position.0,
                                data.block_position.1,
                                data.block_position.2,
                                face,
                                data.click_position.0,
                                data.click_position.1,
                                data.click_position.2,
                            );

                            tracing::debug!(
                                "Item use on block at ({}, {}, {}) face={}",
                                data.block_position.0,
                                data.block_position.1,
                                data.block_position.2,
                                data.block_face
                            );
                        }
                        ItemUseAction::ClickAir => {
                            // Use item in air (eat food, throw ender pearl, etc.)
                            session.use_item(Hand::MainHand);

                            tracing::debug!("Item use in air");
                        }
                        ItemUseAction::BreakBlock => {
                            // Creative mode instant break
                            // This is typically handled by player_action translator
                            tracing::debug!(
                                "Creative break at ({}, {}, {})",
                                data.block_position.0,
                                data.block_position.1,
                                data.block_position.2
                            );
                        }
                    }
                }
            }
            TransactionType::ItemUseOnEntity => {
                if let Some(data) = &packet.item_use_on_entity_data {
                    // Get the entity from cache
                    let entity_cache = session.entity_cache().read();
                    let entity = entity_cache.get_entity_by_geyser_id(data.entity_runtime_id);

                    if let Some(entity) = entity {
                        let entity_id = entity.entity_id();
                        drop(entity_cache);

                        match data.action {
                            ItemUseOnEntityAction::Interact => {
                                // Right-click entity - send interact packet
                                // The Bedrock client sends click position but Java INTERACT
                                // doesn't require it for basic interact action
                                session.send_entity_interact(
                                    entity_id,
                                    InteractAction::Interact,
                                    Hand::MainHand,
                                );

                                tracing::debug!("Entity interact: {}", entity_id);
                            }
                            ItemUseOnEntityAction::Attack => {
                                // Left-click entity - attack
                                session.send_entity_interact(
                                    entity_id,
                                    InteractAction::Attack,
                                    Hand::MainHand,
                                );

                                // Send arm swing
                                session.send_arm_swing();

                                tracing::debug!("Entity attack: {}", entity_id);
                            }
                        }
                    } else {
                        tracing::debug!(
                            "Item use on unknown entity {}",
                            data.entity_runtime_id
                        );
                    }
                }
            }
            TransactionType::ItemRelease => {
                if let Some(data) = &packet.item_release_data {
                    match data.action {
                        ItemReleaseAction::Release => {
                            // Release bow/crossbow
                            session.release_item();
                            tracing::debug!("Item release (bow/crossbow)");
                        }
                        ItemReleaseAction::Consume => {
                            // Finish eating/drinking
                            // This is usually automatic on the Java side
                            tracing::debug!("Item consume completed");
                        }
                    }
                }
            }
        }
    }
}

impl BedrockInventoryTransactionTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockInventoryTransactionTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mismatch_transaction() {
        let packet = ServerboundInventoryTransactionPacket {
            legacy_request_id: 0,
            transaction_type: TransactionType::Mismatch,
            has_network_ids: true,
            actions: vec![],
            item_use_data: None,
            item_use_on_entity_data: None,
            item_release_data: None,
        };
        assert_eq!(packet.transaction_type, TransactionType::Mismatch);
    }
}
