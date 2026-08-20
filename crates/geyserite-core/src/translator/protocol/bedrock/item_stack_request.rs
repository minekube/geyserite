//! Bedrock item stack request translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockItemStackRequestTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockItemStackRequestTranslator.java
//!
//! Handles item stack requests which is the modern inventory transaction system
//! introduced in Bedrock 1.16.100.
//!
//! # Known gap: not a full `InventoryHolder.translateRequests()`/`ClickPlan` port
//!
//! Java's `BedrockItemStackRequestTranslator.translate()` is a one-line delegation to
//! `session.getInventoryHolder().translateRequests(packet.getRequests())`, which builds a
//! `ClickPlan` (see `org/geysermc/geyser/inventory/click/ClickPlan.java` and
//! `InventoryHolder.translateRequests()`) - a full simulated-inventory planner shared with
//! the rest of the inventory subsystem. That subsystem lives under
//! `crate::translator::inventory` in this port, which is explicitly out of scope for this
//! translator file (owned by other in-flight work on mount/horse inventory dispatch as of
//! this writing - see `crates/geyserite-core/src/translator/inventory/`).
//!
//! `Take`/`Place`/`Swap`/`Drop`/`BeaconPayment`/`CraftLoom` below call real
//! `GeyserSession` methods that send actual Java `ServerboundContainerClickPacket`s and work
//! correctly for the common case (moving items around the player's own inventory).
//! `Destroy`/`Consume`/`Create`/`MineBlock`/`CraftRecipe`/`CraftRecipeAuto`/`CraftCreative`/
//! `CraftRecipeOptional`/`CraftRepairAndDisenchant`/`LabTableCombine` are no-ops (log only, no
//! packet sent) pending that `ClickPlan` port - crafting via the modern
//! `ItemStackRequestPacket` path does not work yet. This is a real, currently-unported gap,
//! not an intentional design choice; wiring this translator in is still a net improvement
//! over the previous state (the whole packet was silently dropped), since basic inventory
//! item movement now works.
//!
//! TODO: Blocked on porting `ClickPlan`/`InventoryHolder.translateRequests()` (Java:
//! `org/geysermc/geyser/inventory/click/ClickPlan.java`,
//! `org/geysermc/geyser/inventory/InventoryHolder.java`) into `crate::translator::inventory`
//! to implement the Destroy/Consume/Create/MineBlock/Craft*/LabTableCombine branches below.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use bedrock_protocol_rs::packet::{
    ItemStackRequestAction, ItemStackRequestPacket, ItemStackResponse,
    ItemStackResponsePacket,
};

/// Translator for Bedrock item stack request packets
pub struct BedrockItemStackRequestTranslator;

impl PacketTranslator<ItemStackRequestPacket> for BedrockItemStackRequestTranslator {
    fn translate(&self, session: &GeyserSession, packet: ItemStackRequestPacket) {
        // The item stack request system is the modern inventory transaction system.
        // Java Geyser delegates to InventoryHolder.translateRequests() which uses
        // a ClickPlan for complex operations. Our implementation directly handles
        // each action type and sends Java ServerboundContainerClickPackets via
        // session methods (handle_inventory_take, handle_inventory_place, etc.).

        for request in &packet.requests {
            let request_id = request.request_id;

            tracing::debug!(
                "Item stack request {}: {} actions",
                request_id,
                request.actions.len()
            );

            let success = true;

            for action in &request.actions {
                match action {
                    ItemStackRequestAction::Take { count, source, destination } => {
                        // Taking items from a slot to cursor
                        tracing::trace!(
                            "Take {} items from container {:?} slot {} -> container {:?} slot {}",
                            count,
                            source.container_name,
                            source.slot,
                            destination.container_name,
                            destination.slot
                        );
                        session.handle_inventory_take(
                            *count,
                            format!("{:?}", source.container_name),
                            source.slot as i32,
                            format!("{:?}", destination.container_name),
                            destination.slot as i32,
                        );
                    }
                    ItemStackRequestAction::Place { count, source, destination } => {
                        // Placing items from cursor to slot
                        tracing::trace!(
                            "Place {} items from container {:?} slot {} -> container {:?} slot {}",
                            count,
                            source.container_name,
                            source.slot,
                            destination.container_name,
                            destination.slot
                        );
                        session.handle_inventory_place(
                            *count,
                            format!("{:?}", source.container_name),
                            source.slot as i32,
                            format!("{:?}", destination.container_name),
                            destination.slot as i32,
                        );
                    }
                    ItemStackRequestAction::Swap { source, destination } => {
                        // Swapping items between slots
                        tracing::trace!(
                            "Swap container {:?} slot {} <-> container {:?} slot {}",
                            source.container_name,
                            source.slot,
                            destination.container_name,
                            destination.slot
                        );
                        session.handle_inventory_swap(
                            format!("{:?}", source.container_name),
                            source.slot as i32,
                            format!("{:?}", destination.container_name),
                            destination.slot as i32,
                        );
                    }
                    ItemStackRequestAction::Drop { count, source, randomly } => {
                        // Dropping items
                        tracing::trace!(
                            "Drop {} items from container {:?} slot {} (randomly: {})",
                            count,
                            source.container_name,
                            source.slot,
                            randomly
                        );
                        session.handle_inventory_drop(
                            *count,
                            format!("{:?}", source.container_name),
                            source.slot as i32,
                            *randomly,
                        );
                    }
                    ItemStackRequestAction::Destroy { count, source } => {
                        // TODO: Blocked on ClickPlan port (see module doc) - creative mode
                        // item destruction isn't sent to the Java server yet.
                        tracing::trace!(
                            "Destroy {} items from container {:?} slot {} (not yet sent to Java - see module doc)",
                            count,
                            source.container_name,
                            source.slot
                        );
                    }
                    ItemStackRequestAction::Consume { count, source } => {
                        // TODO: Blocked on ClickPlan port (see module doc) - crafting
                        // ingredient consumption isn't sent to the Java server yet.
                        tracing::trace!(
                            "Consume {} items from container {:?} slot {} (not yet sent to Java - see module doc)",
                            count,
                            source.container_name,
                            source.slot
                        );
                    }
                    ItemStackRequestAction::Create { slot } => {
                        // TODO: Blocked on ClickPlan port (see module doc) - crafting result
                        // slot creation isn't sent to the Java server yet.
                        tracing::trace!("Create at slot {} (not yet sent to Java - see module doc)", slot);
                    }
                    ItemStackRequestAction::BeaconPayment { primary_effect, secondary_effect } => {
                        // Beacon effect selection
                        tracing::debug!(
                            "Beacon payment: primary={}, secondary={}",
                            primary_effect,
                            secondary_effect
                        );
                        session.send_beacon_payment(*primary_effect, *secondary_effect);
                    }
                    ItemStackRequestAction::MineBlock { hotbar_slot, predicted_durability, stack_network_id } => {
                        // TODO: Blocked on ClickPlan port (see module doc) - tool durability
                        // updates from mining aren't sent to the Java server yet.
                        tracing::trace!(
                            "Mine block: hotbar_slot={}, durability={}, stack_id={} (not yet sent to Java - see module doc)",
                            hotbar_slot,
                            predicted_durability,
                            stack_network_id
                        );
                    }
                    ItemStackRequestAction::CraftRecipe { recipe_network_id, number_of_requested_crafts } => {
                        // TODO: Blocked on ClickPlan port (see module doc) - crafting via the
                        // modern ItemStackRequest path isn't sent to the Java server yet.
                        tracing::debug!(
                            "Craft recipe {} x{} (not yet sent to Java - see module doc)",
                            recipe_network_id,
                            number_of_requested_crafts
                        );
                    }
                    ItemStackRequestAction::CraftRecipeAuto { recipe_network_id, number_of_requested_crafts, times_crafted, .. } => {
                        // TODO: Blocked on ClickPlan port (see module doc) - shift-click auto
                        // crafting isn't sent to the Java server yet.
                        tracing::debug!(
                            "Auto craft recipe {} x{} (times={}) (not yet sent to Java - see module doc)",
                            recipe_network_id,
                            number_of_requested_crafts,
                            times_crafted
                        );
                    }
                    ItemStackRequestAction::CraftCreative { creative_item_network_id, number_of_requested_crafts } => {
                        // Check if player is in creative mode before allowing
                        if session.game_mode() != 1 {
                            tracing::debug!(
                                "Denied creative craft - player not in creative mode (game_mode={})",
                                session.game_mode()
                            );
                            continue;
                        }
                        // TODO: Blocked on ClickPlan port (see module doc) - creative-mode
                        // item spawning isn't sent to the Java server yet.
                        tracing::trace!(
                            "Creative craft item {} x{} (not yet sent to Java - see module doc)",
                            creative_item_network_id,
                            number_of_requested_crafts
                        );
                    }
                    ItemStackRequestAction::CraftRecipeOptional { recipe_network_id, filtered_string_index } => {
                        // TODO: Blocked on ClickPlan port (see module doc) - stonecutter/loom
                        // filtered recipe crafting isn't sent to the Java server yet.
                        tracing::debug!(
                            "Craft recipe optional {} (filter_idx={}) (not yet sent to Java - see module doc)",
                            recipe_network_id,
                            filtered_string_index
                        );
                    }
                    ItemStackRequestAction::CraftRepairAndDisenchant { recipe_network_id, number_of_requested_crafts, repair_cost } => {
                        // TODO: Blocked on ClickPlan port (see module doc) - grindstone
                        // repair/disenchant isn't sent to the Java server yet.
                        tracing::debug!(
                            "Grindstone: recipe={}, crafts={}, cost={} (not yet sent to Java - see module doc)",
                            recipe_network_id,
                            number_of_requested_crafts,
                            repair_cost
                        );
                    }
                    ItemStackRequestAction::CraftLoom { pattern_id, times_crafted } => {
                        tracing::debug!("Loom pattern: {} x{}", pattern_id, times_crafted);
                        session.send_loom_pattern(pattern_id.clone());
                    }
                    ItemStackRequestAction::LabTableCombine => {
                        // Intentionally unhandled: Education Edition feature with no Java
                        // Edition equivalent. Java Geyser's InventoryHolder/ClickPlan action
                        // handling has no LAB_TABLE_COMBINE case either.
                        tracing::debug!("Lab table combine (Education Edition feature) - intentionally not forwarded to Java");
                    }
                    // Handle deprecated variants with a catch-all pattern
                    // These are: PlaceInItemContainer, TakeFromItemContainer, CraftNonImplementedDeprecated, CraftResultsDeprecated
                    _ => {
                        tracing::warn!("Deprecated or unknown item stack request action received");
                    }
                }
            }

            // Send stack response after processing
            send_stack_response(session, request_id, success);
        }
    }
}

/// Send an item stack response back to the client
///
/// Based on Java's sendItemStackResponse logic
fn send_stack_response(session: &GeyserSession, request_id: i32, success: bool) {
    // Build response using bedrock_protocol_rs types
    let response = if success {
        ItemStackResponse::success(request_id, vec![])
    } else {
        ItemStackResponse::error(request_id)
    };

    let packet = ItemStackResponsePacket::with_entries(vec![response]);

    session.send_packet(&packet);
    tracing::trace!("Stack response for request {}: {}", request_id, if success { "success" } else { "failed" });
}

impl BedrockItemStackRequestTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockItemStackRequestTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_translator_creation() {
        let translator = BedrockItemStackRequestTranslator::new();
        let default_translator = BedrockItemStackRequestTranslator::default();
        // Both should compile and be valid
        let _ = translator;
        let _ = default_translator;
    }
}
