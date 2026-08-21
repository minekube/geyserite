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
//!
//! KNOWN GAP: `ItemUseOnEntityAction::Interact` (action byte 0) here sends a
//! single `ServerboundInteractPacket` for `Hand::MainHand` only, with a
//! zeroed location. Java's real handler for this case,
//! `processEntityInteraction`, loops over `EntityUtils.HANDS` (main hand,
//! then off hand), sending a location-carrying `ServerboundInteractPacket`
//! per hand (the click position relative to the entity, world-border-checked
//! first), and locally calls the entity's `interactAt(hand)`/`interact(hand)`
//! overrides to decide whether to stop after the first hand and whether to
//! send a client-side `ServerboundSwingPacket` for off-hand successes. None
//! of that per-entity `InteractionResult` override system
//! (`Entity#interact`/`interactAt`, overridden per mob for leashing,
//! feeding, boat/vehicle boarding, villager trading, etc.) exists in the
//! Rust port yet - it is a separate, large porting effort (same class of gap
//! as `BlockBreakHandler` being unwired, see `block_break.rs`'s module doc),
//! not something introduced or fixed by the protocol 775 (26.1)
//! `ServerboundInteractPacket`/`ServerboundAttackPacket` split. This
//! single-hand/zero-location call is a pre-existing simplification that
//! predates that split; it is wire-format-correct for what it does send, just
//! not feature-complete relative to Java. See
//! `BedrockInventoryTransactionTranslator.java#processEntityInteraction` for
//! the full logic to port.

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
    /// Selected hotbar slot reported with the transaction.
    pub hotbar_slot: i32,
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
        use geyserite_protocol_java::packets::serverbound::{Direction, Hand};

        // Bedrock can send this packet before MobEquipment when switching and immediately using
        // or dropping an item. Synchronize the slot first so Java receives the action for the
        // correct item.
        session.check_book_edit_for_send();
        if packet.hotbar_slot != session.player_inventory().read().held_item_slot() as i32 {
            session.switch_held_slot(packet.hotbar_slot);
        }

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
                                // Right-click entity - send interact packet.
                                // Simplified: sends one Hand::MainHand packet with a zeroed
                                // location, rather than Java's real per-hand loop with the
                                // actual click position - see this file's module-level
                                // KNOWN GAP note above (processEntityInteraction) for why.
                                session.send_entity_interact(entity_id, Hand::MainHand);

                                tracing::debug!("Entity interact: {}", entity_id);
                            }
                            ItemUseOnEntityAction::Attack => {
                                // Left-click entity - attack. Protocol 775 (26.1) split ATTACK
                                // out of ServerboundInteractPacket into its own
                                // ServerboundAttackPacket (entity ID only, no hand/sneaking -
                                // see send_entity_attack's doc), matching Java's
                                // BedrockInventoryTransactionTranslator ITEM_USE_ON_ENTITY
                                // action=1 case.
                                session.send_entity_attack(entity_id);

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
            hotbar_slot: 6,
            actions: vec![],
            item_use_data: None,
            item_use_on_entity_data: None,
            item_release_data: None,
        };
        assert_eq!(packet.transaction_type, TransactionType::Mismatch);
        assert_eq!(packet.hotbar_slot, 6);
    }

    // Protocol 775 (26.1) split `ServerboundInteractPacket`'s old `ATTACK` action into its own
    // `ServerboundAttackPacket`. These tests lock in the wire-level shape of what
    // `GeyserSession::send_entity_interact`/`send_entity_attack` (called from the
    // `ItemUseOnEntityAction::Interact`/`Attack` match arms above) actually construct, matching
    // MCProtocolLib's `ServerboundInteractPacket`/`ServerboundAttackPacket.java` exactly.

    #[test]
    fn test_item_use_on_entity_interact_sends_interact_packet_not_attack() {
        use bytes::BytesMut;
        use geyserite_protocol_java::MinecraftPacket;
        use geyserite_protocol_java::packets::serverbound::{Hand, ServerboundInteractPacket};

        // Mirrors `session.send_entity_interact(entity_id, Hand::MainHand)` from the
        // `ItemUseOnEntityAction::Interact` arm.
        let packet = ServerboundInteractPacket::interact(99, Hand::MainHand, true);

        // Matches Java's `new ServerboundInteractPacket(entityId, Vector3d.ZERO,
        // session.isSneaking())` 3-arg constructor, which defaults hand to MAIN_HAND and leaves
        // location at zero for the non-INTERACT_AT case.
        assert_eq!(packet.entity_id, 99);
        assert_eq!(packet.hand, Hand::MainHand);
        assert_eq!(packet.location, (0.0, 0.0, 0.0));
        assert!(packet.sneaking);

        // Round-trip through the wire to prove the encoding matches what a Java-side decoder
        // (ServerboundInteractPacket(ByteBuf)) expects: entityId varint, hand varint, LpVec3
        // location, sneaking bool - i.e. it still carries hand/location/sneaking on the wire,
        // unlike the now-separate attack packet (see next test).
        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        let mut frozen = buf.freeze();
        let decoded =
            ServerboundInteractPacket::deserialize(&mut frozen).expect("should decode");
        assert_eq!(decoded.entity_id, 99);
        assert_eq!(decoded.hand, Hand::MainHand);
        assert_eq!(decoded.location, (0.0, 0.0, 0.0));
        assert!(decoded.sneaking);
    }

    #[test]
    fn test_item_use_on_entity_attack_sends_attack_packet_with_no_hand_or_sneaking_payload() {
        use bytes::BytesMut;
        use geyserite_protocol_java::MinecraftPacket;
        use geyserite_protocol_java::packets::serverbound::ServerboundAttackPacket;

        // Mirrors `session.send_entity_attack(entity_id)` from the `ItemUseOnEntityAction::Attack`
        // arm. Note there is no hand or sneaking parameter at all anymore - the split packet
        // carries neither (matches ServerboundAttackPacket.java: `private final int entityId;`
        // only).
        let packet = ServerboundAttackPacket::new(99);
        assert_eq!(packet.entity_id, 99);

        let mut buf = BytesMut::new();
        packet.encode(&mut buf);

        // A single-byte varint entity ID (99 fits in one byte) with nothing else appended proves
        // no hand/sneaking data is sent on the wire for attacks anymore - the key behavioral
        // difference the protocol 775 split introduced versus the old combined
        // ServerboundInteractPacket(entityId, InteractAction.ATTACK, sneaking) shape.
        assert_eq!(buf.len(), 1);

        let mut frozen = buf.freeze();
        let decoded = ServerboundAttackPacket::deserialize(&mut frozen).expect("should decode");
        assert_eq!(decoded.entity_id, 99);
    }

    #[test]
    fn test_item_use_on_entity_interact_and_attack_produce_different_packet_ids() {
        use geyserite_protocol_java::packets::serverbound::{
            ServerboundAttackPacket, ServerboundInteractPacket,
        };

        // Interact and Attack are now fully separate packets (separate IDs in the game state
        // registry), not two variants of one packet distinguished by an action byte.
        assert_ne!(
            ServerboundInteractPacket::PACKET_ID,
            ServerboundAttackPacket::PACKET_ID
        );
    }
}
