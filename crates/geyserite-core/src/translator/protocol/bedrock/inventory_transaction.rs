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
//! click-distance checks, and the world border checks
//! (`WorldBorder.isInsideBorderBoundaries`) - each of which calls
//! `BlockUtils.restoreCorrectBlock`/`restoreCorrectBlockAndItem` to visually
//! roll back the client's speculative placement. Neither
//! `BlockUtils.restoreCorrectBlock` nor this validation exists in the Rust
//! port yet (pre-existing gap, not introduced by any single upstream commit).
//! `canInteractWithBlock` itself is ported (see [`can_interact_with_block`]
//! below), consumed so far only by `BlockBreakHandler`'s block-*breaking*
//! path (`crate::session::cache::block_break`), not yet by this
//! block-*placement* validation chain.
//! Upstream commit cb3e60fa3 (world border shrink/grow fix, ported in
//! b3cb9ffb9..53a0ed514 batch) extended `restoreCorrectBlock` with a hotbar
//! `slot` parameter for `PlayerInventoryHolder.updateSlot` - that change is
//! also not applicable until the base function is ported. See
//! `BedrockInventoryTransactionTranslator.java` (translate ItemUse/ClickBlock
//! branch) for the full validation to port.
//!
//! Entity interactions with a ported result handler use Java's
//! `processEntityInteraction` ordering: reject targets outside the world border,
//! send location-bearing packets for main hand then off hand, evaluate
//! `interactAt`/`interact` after each packet, and synthesize the off-hand swing
//! Java expects when that hand succeeds. Other entity types retain the historical
//! single-main-hand behavior until their own Java override hierarchy is ported;
//! treating an unknown override as `PASS` would incorrectly send duplicate actions.

use bedrock_protocol_rs::packet::LegacySetItemSlotData;

use crate::inventory::InventoryHolderRef;
use crate::session::GeyserSession;
use crate::skin::fake_head_provider::{is_player_head, restore_original_skin, HELMET_SLOT};
use crate::skin::Avatar;
use crate::translator::PacketTranslator;
use bedrock_protocol_rs::packet::{InventorySourceFlag, InventorySourceType};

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

/// Transaction action
#[derive(Debug, Clone)]
pub struct TransactionAction {
    /// Source type
    pub source_type: InventorySourceType,
    /// Window ID
    pub window_id: i32,
    /// What happens to an item in the world, for `InventorySourceType::WorldInteraction`
    pub source_flag: InventorySourceFlag,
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
    /// Slots the client has already changed itself
    pub legacy_slots: Vec<LegacySetItemSlotData>,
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

        if is_book_edit(session, &packet) {
            // BedrockBookEditTranslator handles these
            return;
        }
        session.check_book_edit_for_send();

        // Bedrock can send this packet before MobEquipment when switching and immediately using
        // or dropping an item. Synchronize the slot first so Java receives the action for the
        // correct item. The other transactions don't contain the selected slot: Geyser reads it
        // as 0 there, and selects the first slot on the server with every dropped item.
        let has_hotbar_slot = !matches!(
            packet.transaction_type,
            TransactionType::Normal | TransactionType::Mismatch
        );
        if has_hotbar_slot
            && packet.hotbar_slot != session.player_inventory().read().held_item_slot() as i32
        {
            session.switch_held_slot(packet.hotbar_slot);
        }

        match packet.transaction_type {
            TransactionType::Normal => {
                // Normal inventory transactions are handled by ItemStackRequest on modern clients
                // For legacy clients, this would process inventory slot changes
                tracing::trace!(
                    "Normal inventory transaction: {} actions",
                    packet.actions.len()
                );

                // Handle drop item from hotbar
                if packet.actions.len() == 2 {
                    // Bedrock protocol 1001 (26.30) reverses the order of the normal
                    // transaction's world and container actions. Matches
                    // `GameProtocol.is26_30orHigher(session.protocolVersion())`.
                    let (world_action, container_action) =
                        if normal_actions_are_reversed(session.protocol_version()) {
                            (&packet.actions[1], &packet.actions[0])
                        } else {
                            (&packet.actions[0], &packet.actions[1])
                        };

                    if world_action.source_type == InventorySourceType::WorldInteraction
                        && world_action.source_flag == InventorySourceFlag::DropItem
                    {
                        // Determine if dropping full stack or single item
                        let drop_count =
                            world_action.new_item.as_ref().map(|i| i.count).unwrap_or(0);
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
                            session.drop_hotbar_item(drop_slot, drop_all);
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
                    // Using a rod on a block or in the air reels the client's own bobber in
                    // right away; see `GeyserSession::mark_fishing_hooks_retrieved_by_client`.
                    // Uses the session's own tracked held item (Java-side, already kept in sync
                    // via the hotbar-slot switch above) rather than the packet's Bedrock-network
                    // item id, since there's no Bedrock-network-id -> Java-identifier lookup.
                    // Ported from GeyserMC/Geyser@506f8b179 (#6665).
                    let is_rod = session
                        .item_mappings()
                        .get_mapping(session.player_inventory().read().item_in_hand().java_id())
                        .is_some_and(|mapping| mapping.java_identifier == "minecraft:fishing_rod");
                    if is_rod
                        && matches!(data.action, ItemUseAction::ClickBlock | ItemUseAction::ClickAir)
                    {
                        session.mark_fishing_hooks_retrieved_by_client();
                    }

                    match data.action {
                        ItemUseAction::ClickBlock => {
                            let no_scaffolding =
                                crate::GeyserImpl::instance().config().gameplay.disable_bedrock_scaffolding;
                            if no_scaffolding && is_god_bridging(data.block_face, session.player_entity().base().yaw()) {
                                restore_block_on_face(session, data);
                                return;
                            }

                            let now = current_time_millis();
                            let already_clicked = is_duplicate_block_click(
                                now,
                                session.last_interaction_time(),
                                data.block_position,
                                session.last_interaction_block_position(),
                                data.block_face,
                                session.last_interaction_block_face(),
                            );

                            session.set_last_interaction_block_position(data.block_position);
                            let player_position = session.player_entity().base().position();
                            session.set_last_interaction_player_position((
                                player_position.x,
                                player_position.y,
                                player_position.z,
                            ));
                            session.set_last_interaction_block_face(data.block_face);

                            if already_clicked {
                                if (0..=8).contains(&data.hotbar_slot) {
                                    let java_slot = session
                                        .player_inventory()
                                        .read()
                                        .offset_for_hotbar(data.hotbar_slot as usize);
                                    InventoryHolderRef::Player
                                        .update_slot(session, java_slot as i32);
                                }
                                return;
                            }
                            // Only update the timestamp for an accepted click, so holding the
                            // button continues to produce interactions at Java's cadence.
                            session.set_last_interaction_time(now);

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

                            let cursor_x = fix_cursor_value(data.click_position.0);
                            let cursor_y = fix_cursor_value(data.click_position.1);
                            let cursor_z = fix_cursor_value(data.click_position.2);

                            // Send UseItemOnPacket to Java server
                            session.use_item_on(
                                Hand::MainHand,
                                data.block_position.0,
                                data.block_position.1,
                                data.block_position.2,
                                face,
                                cursor_x,
                                cursor_y,
                                cursor_z,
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
                            let held = session.player_inventory().read().item_in_hand().clone();
                            session.remember_current_book(&held);
                            session.use_item(Hand::MainHand);
                            restore_skin_below_swapped_head(session, &packet);
                            if held.bundle_data().is_some() {
                                let ticks = session.ticks() as i64;
                                session.bundle_cache().write().await_release(ticks);
                            }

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

                        if session.game_mode() == 3 {
                            session.send_spectator_entity_action(entity_id);
                            return;
                        }

                        match data.action {
                            ItemUseOnEntityAction::Interact => {
                                process_entity_interaction(session, data, entity.as_ref());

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
                        tracing::debug!("Item use on unknown entity {}", data.entity_runtime_id);
                    }
                }
            }
            TransactionType::ItemRelease => {
                if let Some(data) = &packet.item_release_data {
                    match data.action {
                        ItemReleaseAction::Release => {
                            // Release bow/crossbow
                            session.bundle_cache().write().mark_release();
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

/// Whether the player places a block on the side they look away from. Java players can't do that.
fn is_god_bridging(block_face: i32, yaw: f32) -> bool {
    match block_face {
        2 => yaw <= -135.0 || yaw > 135.0,
        3 => yaw <= 45.0 && yaw > -45.0,
        4 => yaw > 45.0 && yaw <= 135.0,
        5 => yaw <= -45.0 && yaw > -135.0,
        _ => false,
    }
}

/// Removes the block that the client already placed.
fn restore_block_on_face(session: &GeyserSession, data: &ItemUseData) {
    let (x, y, z) = data.block_position;
    let (x, y, z) = match data.block_face {
        2 => (x, y, z - 1),
        3 => (x, y, z + 1),
        4 => (x - 1, y, z),
        5 => (x + 1, y, z),
        _ => return,
    };
    let state = session.chunk_cache().read().get_block_at(x, y, z);
    let position = crate::util::block_utils::BlockPos::new(x, y, z);
    crate::util::block_utils::restore_correct_block_and_item(session, position, state, data.hotbar_slot);
}

/// Whether a transaction is about the pages of the book in the hand
fn is_book_edit(session: &GeyserSession, packet: &ServerboundInventoryTransactionPacket) -> bool {
    let [container_action, _, _] = packet.actions.as_slice() else { return false };
    packet.transaction_type == TransactionType::Normal
        && container_action.source_type == InventorySourceType::Container
        && session.player_inventory().read().held_item_slot() == container_action.slot as usize
        && container_action.old_item.as_ref().map(|item| item.network_id)
            == session.item_mappings().get_bedrock_definition("minecraft:writable_book")
}

/// Bedrock 26.30 / protocol 1001 changed NORMAL transaction action ordering.
fn normal_actions_are_reversed(protocol_version: i32) -> bool {
    protocol_version >= 1001
}

/// The player swaps an armor piece with the one in the hand. The inventory follows only once the
/// server has answered, but by then the skin has to be back.
fn restore_skin_below_swapped_head(
    session: &GeyserSession,
    packet: &ServerboundInventoryTransactionPacket,
) {
    const ARMOR: i8 = 6;
    let ([action], [slots, ..]) = (packet.actions.as_slice(), packet.legacy_slots.as_slice()) else {
        return;
    };
    let swaps_helmet = slots.container_id == ARMOR
        && action.old_item.as_ref().is_some_and(|item| item.count > 0)
        && (0..=8).contains(&packet.hotbar_slot)
        && slots.slots.first() == Some(&0);
    if !swaps_helmet {
        return;
    }
    let helmet = session.player_inventory().read().get_item(HELMET_SLOT as usize).clone();
    if is_player_head(session, &helmet) {
        restore_original_skin(session, Avatar::own(session));
    }
}

fn current_time_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis() as u64)
}

fn is_duplicate_block_click(
    now: u64,
    last_time: u64,
    block_position: (i32, i32, i32),
    last_block_position: (i32, i32, i32),
    block_face: i32,
    last_block_face: i32,
) -> bool {
    now.saturating_sub(last_time) < 110
        && block_position == last_block_position
        && block_face == last_block_face
}

/// Whether the player (at `player_position`, already raised to eye height by the caller - see
/// `BlockBreakHandler.canBreak`'s `session.getPlayerEntity().position().up(session.getEyeHeight())`
/// call site) is within block-interaction range of the block at `block_position`.
///
/// Ported from: `BedrockInventoryTransactionTranslator.canInteractWithBlock`.
pub fn can_interact_with_block(
    session: &GeyserSession,
    player_position: crate::entity::Vec3f,
    block_position: (i32, i32, i32),
) -> bool {
    use crate::entity::player::AttributeType;

    // ViaVersion sends this 1.20.5+ attribute also, so older servers will have correct range
    // checks.
    let block_interaction_range = session
        .player_entity()
        .attribute_value(AttributeType::BlockInteractionRange) as f64;

    is_within_interaction_range(player_position, block_position, block_interaction_range)
}

/// Pure geometry underlying [`can_interact_with_block`], split out for direct testing.
fn is_within_interaction_range(
    player_position: crate::entity::Vec3f,
    block_position: (i32, i32, i32),
    block_interaction_range: f64,
) -> bool {
    // Mojmap Player#canInteractWithBlock
    let additional_range_check = block_interaction_range + 1.0;

    // AABB.<init>(BlockPos)
    let min_x = block_position.0 as f32;
    let min_y = block_position.1 as f32;
    let min_z = block_position.2 as f32;
    let max_x = block_position.0 as f32 + 1.0;
    let max_y = block_position.1 as f32 + 1.0;
    let max_z = block_position.2 as f32 + 1.0;

    // AABB#distanceToSqr
    let diff_x = (min_x - player_position.x).max(player_position.x - max_x).max(0.0);
    let diff_y = (min_y - player_position.y).max(player_position.y - max_y).max(0.0);
    let diff_z = (min_z - player_position.z).max(player_position.z - max_z).max(0.0);

    ((diff_x * diff_x + diff_y * diff_y + diff_z * diff_z) as f64) < (additional_range_check * additional_range_check)
}

/// Clamp Bedrock's foot-relative scaffolding cursor values into the range Java servers accept.
fn fix_cursor_value(value: f32) -> f32 {
    if value <= -0.5 {
        -0.25
    } else if value >= 2.0 {
        1.25
    } else {
        value
    }
}

/// Process a Bedrock right-click, using Java's exact two-hand ordering when the
/// target has a ported interaction-result hierarchy.
///
/// Ported from: `BedrockInventoryTransactionTranslator.processEntityInteraction`.
fn process_entity_interaction(
    session: &GeyserSession,
    packet: &ItemUseOnEntityData,
    entity: &dyn crate::entity::Entity,
) {
    use geyserite_protocol_java::packets::serverbound::Hand;

    let entity_position = entity.position();
    if !session
        .world_border()
        .is_inside_boundaries(entity_position.x, entity_position.z)
    {
        return;
    }

    let click_position = relative_entity_click(packet.click_position, entity.bedrock_position());
    const SPECTATOR_GAME_MODE: u32 = 3;
    let spectator = session.game_mode() == SPECTATOR_GAME_MODE;
    let mut hands = Vec::with_capacity(2);
    let mut swing = None;

    for hand in [Hand::MainHand, Hand::OffHand] {
        hands.push(hand);

        if !entity.handles_interaction_results() {
            break;
        }

        if spectator {
            continue;
        }

        let mut result = entity.interact_at(session, hand);
        if !result.consumes_action() {
            result = entity.interact(session, hand);
        }
        if result.consumes_action() {
            if result.should_swing() && hand == Hand::OffHand {
                swing = Some(hand);
            }
            break;
        }
    }

    session.send_entity_interaction_sequence(entity.entity_id(), click_position, hands, swing);
}

fn relative_entity_click(
    click: (f32, f32, f32),
    bedrock_position: crate::entity::Vec3f,
) -> (f64, f64, f64) {
    (
        f64::from(click.0 - bedrock_position.x),
        f64::from(click.1 - bedrock_position.y),
        f64::from(click.2 - bedrock_position.z),
    )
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
    fn cursor_clamp_matches_scaffolding_bridge_fix() {
        assert_eq!(fix_cursor_value(-2.0), -0.25);
        assert_eq!(fix_cursor_value(-0.5), -0.25);
        assert_eq!(fix_cursor_value(-0.49), -0.49);
        assert_eq!(fix_cursor_value(1.99), 1.99);
        assert_eq!(fix_cursor_value(2.0), 1.25);
        assert_eq!(fix_cursor_value(3.0), 1.25);
    }

    #[test]
    fn god_bridging_is_placing_behind_the_own_view() {
        // North, south, west and east with the yaw that looks there
        for (face, yaw) in [(2, 180.0), (3, 0.0), (4, 90.0), (5, -90.0)] {
            assert!(is_god_bridging(face, yaw));
            assert!((2..6).filter(|other| *other != face).all(|other| !is_god_bridging(other, yaw)));
        }
        assert!(is_god_bridging(2, -170.0));
        assert!(!is_god_bridging(1, 0.0));
    }

    #[test]
    fn interaction_range_accepts_adjacent_block_at_default_reach() {
        // Vanilla default block interaction range is 4.5.
        let player = crate::entity::Vec3f::new(0.0, 1.62, 0.0);
        assert!(is_within_interaction_range(player, (1, 0, 0), 4.5));
    }

    #[test]
    fn interaction_range_rejects_block_far_outside_reach() {
        let player = crate::entity::Vec3f::new(0.0, 1.62, 0.0);
        assert!(!is_within_interaction_range(player, (20, 0, 0), 4.5));
    }

    #[test]
    fn interaction_range_boundary_is_range_plus_one() {
        // additionalRangeCheck = blockInteractionRange + 1.0; the AABB itself extends the
        // block's own 1x1x1 volume, so the true edge sits at roughly range + 2 blocks away
        // from the player for a block directly ahead.
        let range = 4.5_f64;
        let just_inside = crate::entity::Vec3f::new((range + 1.9) as f32, 0.5, 0.5);
        let just_outside = crate::entity::Vec3f::new((range + 2.1) as f32, 0.5, 0.5);
        assert!(is_within_interaction_range(just_inside, (0, 0, 0), range));
        assert!(!is_within_interaction_range(just_outside, (0, 0, 0), range));
    }

    /// A session with two items in the hotbar, the first of them in the hand
    async fn session_with_items() -> GeyserSession {
        let session = GeyserSession::for_test().await;
        session.set_spawned(true);
        for (slot, count) in [(36, 32), (39, 1)] {
            let item = geyserite_protocol_java::packets::ItemStackJava {
                item_id: 1,
                count,
                ..geyserite_protocol_java::packets::ItemStackJava::empty()
            };
            session.player_inventory_mut().set_item(slot, session.item_from_java(&item));
        }
        session
    }

    /// What Bedrock 26.45 sends for a dropped item: the slot, then what falls into the world
    fn drop_from_hotbar(slot: u32, count: u32) -> ServerboundInventoryTransactionPacket {
        let item = |count| {
            Some(TransactionItem { network_id: 1, count, aux: 0, block_runtime_id: 0 })
        };
        ServerboundInventoryTransactionPacket {
            legacy_request_id: 0,
            transaction_type: TransactionType::Normal,
            has_network_ids: true,
            hotbar_slot: 0,
            actions: vec![
                TransactionAction {
                    source_type: InventorySourceType::Container,
                    window_id: 0,
                    source_flag: InventorySourceFlag::None,
                    slot,
                    old_item: item(count),
                    new_item: item(0),
                },
                TransactionAction {
                    source_type: InventorySourceType::WorldInteraction,
                    window_id: 0,
                    source_flag: InventorySourceFlag::DropItem,
                    slot: 0,
                    old_item: item(0),
                    new_item: item(count),
                },
            ],
            item_use_data: None,
            item_use_on_entity_data: None,
            item_release_data: None,
            legacy_slots: Vec::new(),
        }
    }

    #[tokio::test]
    async fn the_held_stack_is_dropped() {
        use geyserite_protocol_java::packets::serverbound::{
            Direction, PlayerActionStatus, ServerboundPlayerActionPacket as Action,
        };

        let session = session_with_items().await;
        BedrockInventoryTransactionTranslator.translate(&session, drop_from_hotbar(0, 32));

        let mut expected = bytes::BytesMut::new();
        Action::new(PlayerActionStatus::DropItemStack, 0, 0, 0, Direction::Down, 0)
            .encode(&mut expected);
        assert_eq!(*session.sent_java_packets.lock(), [(Action::PACKET_ID, expected.freeze())]);
        assert!(session.player_inventory().read().item_in_hand().is_empty());
    }

    #[tokio::test]
    async fn another_hotbar_slot_is_dropped_with_a_click_and_stays_unselected() {
        use geyserite_protocol_java::packets::serverbound::ServerboundContainerClickPacket;

        let session = session_with_items().await;
        BedrockInventoryTransactionTranslator.translate(&session, drop_from_hotbar(3, 1));

        let ids: Vec<_> = session.sent_java_packets.lock().iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, [ServerboundContainerClickPacket::PACKET_ID]);
        let inventory = session.player_inventory().read();
        assert!(inventory.get_item(39).is_empty());
        assert_eq!((inventory.held_item_slot(), inventory.get_item(36).amount()), (0, 32));
    }

    #[tokio::test]
    async fn dropping_the_held_item_keeps_the_selected_slot() {
        let session = session_with_items().await;
        session.switch_held_slot(3);
        session.sent_java_packets.lock().clear();
        BedrockInventoryTransactionTranslator.translate(&session, drop_from_hotbar(3, 1));

        assert_eq!(session.sent_java_packets.lock().len(), 1);
        assert_eq!(session.player_inventory().read().held_item_slot(), 3);
    }

    #[test]
    fn normal_transaction_action_order_changes_at_protocol_1001() {
        assert!(!normal_actions_are_reversed(1000));
        assert!(normal_actions_are_reversed(1001));
        assert!(normal_actions_are_reversed(1002));
    }

    #[test]
    fn duplicate_click_requires_same_position_face_and_short_interval() {
        let position = (4, 64, -2);
        assert!(is_duplicate_block_click(
            1_100, 1_000, position, position, 3, 3
        ));
        assert!(!is_duplicate_block_click(
            1_110, 1_000, position, position, 3, 3
        ));
        assert!(!is_duplicate_block_click(
            1_100, 1_000, position, position, 3, 2
        ));
        assert!(!is_duplicate_block_click(
            1_100,
            1_000,
            position,
            (5, 64, -2),
            3,
            3,
        ));
    }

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
            legacy_slots: vec![],
        };
        assert_eq!(packet.transaction_type, TransactionType::Mismatch);
        assert_eq!(packet.hotbar_slot, 6);
    }

    // Protocol 775 (26.1) split `ServerboundInteractPacket`'s old `ATTACK` action into its own
    // `ServerboundAttackPacket`. These tests lock in the wire-level shape of what
    // `GeyserSession::send_entity_interaction_sequence`/`send_entity_attack` (called from the
    // `ItemUseOnEntityAction::Interact`/`Attack` paths above) actually construct, matching
    // MCProtocolLib's `ServerboundInteractPacket`/`ServerboundAttackPacket.java` exactly.

    #[test]
    fn test_item_use_on_entity_interact_sends_interact_packet_not_attack() {
        use bytes::BytesMut;
        use geyserite_protocol_java::packets::serverbound::{Hand, ServerboundInteractPacket};
        use geyserite_protocol_java::MinecraftPacket;

        // Mirrors `session.send_entity_interact_at(...)` from `process_entity_interaction`.
        let packet =
            ServerboundInteractPacket::interact_at(99, 1.25, -0.5, 3.0, Hand::MainHand, true);

        // `processEntityInteraction` carries the actual relative click position and selected hand.
        assert_eq!(packet.entity_id, 99);
        assert_eq!(packet.hand, Hand::MainHand);
        assert_eq!(packet.location, (1.25, -0.5, 3.0));
        assert!(packet.sneaking);

        // Round-trip through the wire to prove the encoding matches what a Java-side decoder
        // (ServerboundInteractPacket(ByteBuf)) expects: entityId varint, hand varint, LpVec3
        // location, sneaking bool - i.e. it still carries hand/location/sneaking on the wire,
        // unlike the now-separate attack packet (see next test).
        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        let mut frozen = buf.freeze();
        let decoded = ServerboundInteractPacket::deserialize(&mut frozen).expect("should decode");
        assert_eq!(decoded.entity_id, 99);
        assert_eq!(decoded.hand, Hand::MainHand);
        assert!((decoded.location.0 - 1.25).abs() < 0.001);
        assert!((decoded.location.1 + 0.5).abs() < 0.001);
        assert!((decoded.location.2 - 3.0).abs() < 0.001);
        assert!(decoded.sneaking);
    }

    #[test]
    fn entity_click_is_relative_to_bedrock_offset_position() {
        let relative = relative_entity_click(
            (10.0, 65.0, -3.0),
            crate::entity::Vec3f::new(8.5, 64.25, -5.0),
        );
        assert_eq!(relative, (1.5, 0.75, 2.0));
    }

    #[test]
    fn test_item_use_on_entity_attack_sends_attack_packet_with_no_hand_or_sneaking_payload() {
        use bytes::BytesMut;
        use geyserite_protocol_java::packets::serverbound::ServerboundAttackPacket;
        use geyserite_protocol_java::MinecraftPacket;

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
