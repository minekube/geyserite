//! Bedrock item stack request translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockItemStackRequestTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockItemStackRequestTranslator.java
//!
//! Handles item stack requests which is the modern inventory transaction system
//! introduced in Bedrock 1.16.100.
//!
//! # Known gap: not a full `InventoryHolder.translateRequests()` port
//!
//! Java's `BedrockItemStackRequestTranslator.translate()` is a one-line delegation to
//! `session.getInventoryHolder().translateRequests(packet.getRequests())`, which dispatches
//! per-request to one of several methods on `InventoryTranslator`
//! (`org/geysermc/geyser/translator/inventory/InventoryTranslator.java`) depending on the
//! request's first action and the concrete inventory/container type currently open. Per-
//! container-type translators (`AnvilInventoryTranslator`/`CartographyInventoryTranslator`/
//! `LoomInventoryTranslator`/etc.) are themselves already ported under
//! `crate::translator::inventory` - **that part is not the gap**. The actual gap is that this
//! file (and `GeyserSession::handle_inventory_take`/`_place`/`_swap`/`_drop`, which it calls
//! into) never dispatches to any of them: every `Take`/`Place`/`Swap`/`Drop` action is instead
//! translated directly into `send_container_click_*` calls against window ID 0 (the player's own
//! inventory) regardless of what container is actually open, and without building a `ClickPlan`
//! at all (see the `NOTE` on `GeyserSession`'s "ItemStackRequest Actions" section, above
//! `handle_inventory_take`). Java's real per-container `Type`/grid-size/slot-mapping dispatch,
//! and the `ClickPlan` simulation every one of its methods (including
//! `translateCraftingRequest`/`translateAutoCraftingRequest` below) is built against, is what's
//! actually missing here - not the per-container translator structs themselves. Wiring that in
//! means replacing this whole action-dispatch mechanism, not adding isolated match arms; it is
//! its own substantial port, out of scope for this pass. This translator instead handles each
//! action directly against the player's own inventory, without knowing what container (if any)
//! is currently open - see the per-action doc comments below for exactly what that costs each
//! action.
//!
//! ## `ClickPlan` is not one mechanism for all of these actions
//!
//! A previous version of this doc comment assumed every currently-unhandled action here was
//! blocked on porting `ClickPlan` (`org/geysermc/geyser/inventory/click/ClickPlan.java`) as a
//! single unit. Having now read Java's actual per-action handling
//! (`InventoryTranslator.translateRequest()`/`translateCraftingRequest()`/
//! `translateAutoCraftingRequest()`, and `PlayerInventoryTranslator`'s creative-mode overrides
//! of those same three methods), that assumption was wrong: Java uses at least three genuinely
//! different mechanisms across these actions, and `ClickPlan` (now ported - see
//! `crate::inventory::click::ClickPlan`) is the right one for only one of them:
//!
//! 1. **`ClickPlan`-based** (`CraftRecipe`, `CraftRecipeAuto`, plus `Take`/`Place`/`Consume`
//!    when they appear as later actions within one of those two requests): Java's
//!    `translateCraftingRequest()`/`translateAutoCraftingRequest()` build a `ClickPlan` and
//!    replay simulated clicks against a recipe matched from `session.getCraftingRecipes()`.
//!    This is the one case where `ClickPlan` is genuinely the missing piece - but replaying it
//!    needs the currently-open container resolved to its real `crate::translator::inventory`
//!    type (grid size, slot mapping) the way Java's `InventoryHolder` does, which this
//!    translator's action dispatch doesn't do for any action today (see the module-level "Known
//!    gap" section above) - not because those per-container types don't exist, but because
//!    nothing here constructs one. `GeyserRecipe`/shaped-and-shapeless matching (also already
//!    ported, see `crate::inventory::recipe`) is available; `ClickPlan` alone still isn't
//!    sufficient without that container-dispatch replacement.
//! 2. **Direct local-state + `ServerboundSetCreativeModeSlotPacket`, no `ClickPlan` at all**
//!    (`Destroy`, and creative-mode `Take`/`Place`/`Swap`/`Drop`/`CraftCreative`): Java's
//!    `PlayerInventoryTranslator.translateRequest()`/`translateCreativeRequest()` overrides -
//!    used only when the player's own inventory (not any other container) is open in creative
//!    mode - mutate `GeyserItemStack`s in the local `Inventory` directly and sync via
//!    `ServerboundSetCreativeModeSlotPacket`, never touching `ClickPlan`. `Destroy` is now
//!    ported this way (see [`GeyserSession::handle_inventory_destroy`]). `CraftCreative`
//!    remains unported - it needs the Bedrock creative item list lookup
//!    (`session.getItemMappings().getCreativeItems()`) plus a small multi-action state machine
//!    spanning `CRAFT_CREATIVE`/`CRAFT_RESULTS_DEPRECATED`/`Take`/`Place`/`Drop`/`Destroy`
//!    within one request, which is more than a single-action port and was left for a separate
//!    pass rather than forced through here.
//! 3. **No Java handling path at all - the whole request is rejected** (`Create`,
//!    `LabTableCombine`): neither appears in any `switch` in `InventoryTranslator.java` or
//!    `PlayerInventoryTranslator.java`; every one of Java's three `translate*Request` methods
//!    falls through to `default: return rejectRequest(request)` for them. `Create` is real
//!    (Bedrock sends it for leftover-item recipes like milk buckets -> cake) but genuinely
//!    unimplemented in upstream Java Geyser itself, not just unported here - matching that with
//!    a request-level rejection is not a stub, it is the correct behavior.
//! 4. **A true no-op, correct as-is** (`MineBlock`, and `Consume` outside
//!    `CartographyContainer`): `case MINE_BLOCK: { break; }` and the non-Cartography half of
//!    `case CONSUME` in `InventoryTranslator.translateRequest()` are empty/no-op in Java too -
//!    `MineBlock` exists purely so Bedrock can locally predict tool durability while server-
//!    authoritative mining is confirmed by an entirely separate packet path
//!    (`ServerboundPlayerActionPacket`, not `ItemStackRequestPacket`); Java sends nothing back
//!    for it either. The Cartography-specific and crafting-ingredient-consumption halves of
//!    `Consume` remain unported (the former needs this dispatch to resolve to
//!    `CartographyInventoryTranslator` specifically; the latter is part of the `ClickPlan`-based
//!    crafting pipeline in bucket 1 above) - `CartographyInventoryTranslator` itself already
//!    exists (`crate::translator::inventory::cartography`), it is just never reached from here.
//!
//! `CraftRecipeOptional`/`CraftRepairAndDisenchant`/`CraftLoom` are also a no-op in the generic
//! `translateRequest()` path (bucket 4's shape) *when reached that way*, but Java only reaches
//! real handling for them via `shouldHandleRequestFirst()`/`translateSpecialRequest()`
//! overrides on specific `InventoryTranslator` subclasses (anvils, cartography tables,
//! grindstones, looms) - those subclasses are ported (`crate::translator::inventory::{anvil,
//! cartography, grindstone, loom}`), but again never reached without the same container
//! dispatch. `CraftLoom` below is a partial exception: it calls
//! `GeyserSession::send_loom_pattern`, ported separately and pre-existing before this pass.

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
        // Java Geyser delegates to InventoryHolder.translateRequests(), which dispatches per
        // request to different mechanisms depending on the action - see the module doc comment
        // for exactly which actions use ClickPlan, which use direct local-state mutation plus
        // ServerboundSetCreativeModeSlotPacket, and which Java always rejects outright. Our
        // implementation directly handles each action type and sends Java packets via session
        // methods (handle_inventory_take, handle_inventory_place, etc.).

        for request in &packet.requests {
            let request_id = request.request_id;

            tracing::debug!(
                "Item stack request {}: {} actions",
                request_id,
                request.actions.len()
            );

            // Matches Java's `rejectRequest(request)`: set to `false` when an action has no
            // valid handling path (see the module doc's bucket 3), so the client is told this
            // request failed and resyncs, instead of silently believing it succeeded.
            let mut success = true;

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
                        // Ported from: `PlayerInventoryTranslator.translateRequest()`'s
                        // `DESTROY` case (creative mode only - see module doc bucket 2). Java's
                        // base/survival-mode `translateRequest()` has no `DESTROY` case at all,
                        // so outside creative mode the whole request is rejected there too.
                        tracing::trace!(
                            "Destroy {} items from container {:?} slot {}",
                            count,
                            source.container_name,
                            source.slot
                        );
                        if session.game_mode() != 1 {
                            tracing::debug!(
                                "Denied destroy - player not in creative mode (game_mode={})",
                                session.game_mode()
                            );
                            success = false;
                            continue;
                        }
                        if !session.handle_inventory_destroy(
                            *count,
                            format!("{:?}", source.container_name),
                            source.slot as i32,
                        ) {
                            success = false;
                        }
                    }
                    ItemStackRequestAction::Consume { count, source } => {
                        // Matches Java: `InventoryTranslator.translateRequest()`'s `CONSUME`
                        // case is a genuine no-op outside `CartographyContainer` (see module doc
                        // bucket 4) - no packet is sent for it there either. The
                        // Cartography-specific and crafting-ingredient-consumption behavior
                        // (module doc buckets 1 and 3's sibling) remain unported: they need
                        // `crate::translator::inventory`'s per-container dispatch, which this
                        // translator doesn't have.
                        tracing::trace!(
                            "Consume {} items from container {:?} slot {} (no-op outside cartography/crafting - matches Java)",
                            count,
                            source.container_name,
                            source.slot
                        );
                    }
                    ItemStackRequestAction::Create { slot } => {
                        // Matches Java: `CREATE` (Bedrock's `CreateStackRequestActionData`,
                        // sent for leftover-item recipes like milk buckets -> cake) has no case
                        // in any of `InventoryTranslator`'s or `PlayerInventoryTranslator`'s
                        // `translate*Request` methods - every one falls through to
                        // `default: return rejectRequest(request)`. This is a real upstream
                        // Java Geyser gap, not something unported here (module doc bucket 3);
                        // rejecting the request matches that exactly.
                        tracing::debug!(
                            "Create at slot {} - rejecting request (Java has no CREATE handling either)",
                            slot
                        );
                        success = false;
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
                        // Matches Java: `InventoryTranslator.translateRequest()`'s
                        // `MINE_BLOCK` case is `{ break; }` - a true no-op (module doc bucket
                        // 4), not a stub. Bedrock sends this purely so the client can locally
                        // predict tool durability while mining; server-authoritative block
                        // breaking (and the real durability change) is confirmed through an
                        // entirely different packet path (`ServerboundPlayerActionPacket`, not
                        // `ItemStackRequestPacket`), which Java doesn't touch from here either.
                        tracing::trace!(
                            "Mine block: hotbar_slot={}, durability={}, stack_id={} (no-op - matches Java)",
                            hotbar_slot,
                            predicted_durability,
                            stack_network_id
                        );
                    }
                    ItemStackRequestAction::CraftRecipe { recipe_network_id, number_of_requested_crafts } => {
                        // TODO: Blocked on the container-dispatch replacement (module doc bucket
                        // 1) - Java's `translateCraftingRequest()` matches `recipe_network_id`
                        // against `session.getCraftingRecipes()` (ported - see
                        // `crate::inventory::recipe::RecipeCache`), then replays a `ClickPlan`
                        // (ported - see `crate::inventory::click::ClickPlan`) against the
                        // currently-open container resolved to its real
                        // `crate::translator::inventory` type for grid size and slot mapping.
                        // Both pieces exist; what's missing is this translator resolving "what
                        // container is open" at all (see the module doc's "Known gap" section).
                        tracing::debug!(
                            "Craft recipe {} x{} (not yet sent to Java - see module doc)",
                            recipe_network_id,
                            number_of_requested_crafts
                        );
                    }
                    ItemStackRequestAction::CraftRecipeAuto { recipe_network_id, number_of_requested_crafts, times_crafted, .. } => {
                        // TODO: Blocked on the same container-dispatch replacement as CraftRecipe
                        // above (module doc bucket 1) - Java's `translateAutoCraftingRequest()`
                        // additionally does shaped/shapeless ingredient-slot math against
                        // `GeyserShapedRecipe`/`GeyserShapelessRecipe` (both already ported, see
                        // `crate::inventory::recipe`), so that part is not the blocker either.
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
                            success = false;
                            continue;
                        }
                        // TODO: Blocked on the Bedrock creative item list lookup
                        // (`session.getItemMappings().getCreativeItems()` in Java) plus a
                        // multi-action state machine spanning CRAFT_CREATIVE ->
                        // CRAFT_RESULTS_DEPRECATED -> Take/Place/Drop/Destroy within one
                        // request (`PlayerInventoryTranslator.translateCreativeRequest()` -
                        // module doc bucket 2). Not a `ClickPlan` gap: Java never touches
                        // ClickPlan here either, it mutates local inventory state directly like
                        // `Destroy` does, just across several actions instead of one.
                        tracing::trace!(
                            "Creative craft item {} x{} (not yet sent to Java - see module doc)",
                            creative_item_network_id,
                            number_of_requested_crafts
                        );
                    }
                    ItemStackRequestAction::CraftRecipeOptional { recipe_network_id, filtered_string_index } => {
                        // Matches Java's generic `translateRequest()` path: `CRAFT_RECIPE_OPTIONAL`
                        // is a no-op there too (module doc bucket 4's shape) when reached that
                        // way. Java's real handling (anvil renaming, cartography map cloning)
                        // only happens when this is the *first* action and the concrete
                        // `AnvilInventoryTranslator`/`CartographyInventoryTranslator` overrides
                        // `shouldHandleRequestFirst()`/`translateSpecialRequest()` to catch it -
                        // both translators are ported (`crate::translator::inventory::{anvil,
                        // cartography}`), reaching them just needs the same container-dispatch
                        // replacement as bucket 1 above, not `ClickPlan`.
                        tracing::debug!(
                            "Craft recipe optional {} (filter_idx={}) (not yet sent to Java - see module doc)",
                            recipe_network_id,
                            filtered_string_index
                        );
                    }
                    ItemStackRequestAction::CraftRepairAndDisenchant { recipe_network_id, number_of_requested_crafts, repair_cost } => {
                        // Matches Java's generic `translateRequest()` path: `CRAFT_REPAIR_AND_DISENCHANT`
                        // is a no-op there (module doc bucket 4's shape); `GrindstoneInventoryTranslator`
                        // doesn't override `shouldHandleRequestFirst()` at all, so grindstone
                        // repair/disenchant results come from ordinary Take/Place on the output
                        // slot instead, not this action - not a `ClickPlan` gap.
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
                        // Matches Java: `LAB_TABLE_COMBINE` (Education Edition only) has no
                        // case in any of `InventoryTranslator`'s or `PlayerInventoryTranslator`'s
                        // `translate*Request` methods - every one falls through to
                        // `default: return rejectRequest(request)` (module doc bucket 3).
                        // Previously this logged and silently accepted the request, which does
                        // not match Java; reject it instead.
                        tracing::debug!("Lab table combine (Education Edition feature) - rejecting request (Java has no case for it either)");
                        success = false;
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
