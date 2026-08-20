//! Bundle inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/BundleInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/BundleInventoryTranslator.java
//!
//! Handles bundle inventory interactions for Bedrock clients.
//! Bundles are containers that can hold other items.
//!
//! # Known gap: `handle_bundle_request` is exported but never called
//!
//! Java's real `BundleInventoryTranslator.handleBundle()` (the function this file ports) is
//! invoked from `InventoryTranslator.translateRequests()`
//! (`org/geysermc/geyser/translator/inventory/InventoryTranslator.java:317`), which is Java's
//! entry point for `ItemStackRequestPacket` handling - the same entry point ported to
//! `BedrockItemStackRequestTranslator` at
//! `crates/geyserite-core/src/translator/protocol/bedrock/item_stack_request.rs` in this repo.
//! That file's own module doc already documents that it does not yet call into a full
//! `ClickPlan`/`InventoryHolder.translateRequests()` port (`crate::translator::inventory`), and
//! is explicitly out of scope for this cleanup pass (owned by concurrent in-flight work on
//! mount/horse inventory + `ItemStackRequest`/`ClickPlan` wiring as of this writing).
//!
//! Even setting aside the wiring gap, `handle_bundle_request` below is **not** actually a port
//! of Java's `handleBundle()` - it is a simplified placeholder that rejects any
//! Take/Place/Swap action touching a `DynamicContainer` (bundle) slot. Java's real
//! `handleBundle()` performs the transfer: it distinguishes `TransferItemStackRequestAction`
//! (Take/Place) from `SwapAction`, looks up bundle weight/capacity via
//! `BundleInventoryTranslator.calculateBundleWeight`/`capacityForItemStack`, and drives a
//! `ClickPlan` with `Click.LEFT_BUNDLE`, `Click.LEFT_BUNDLE_FROM_CURSOR`, and
//! `Click.RIGHT_BUNDLE` pseudo-clicks (see `BundleCache.platformConvertSlot` for the Bedrock
//! index flip). That machinery already exists in this Rust port as scaffolding -
//! `calculate_bundle_weight`, `capacity_for_item_stack`, and the `Click::LeftBundle` /
//! `Click::LeftBundleFromCursor` / `Click::RightBundle` variants all live in
//! `crates/geyserite-core/src/inventory/click/click_plan.rs` (also out of scope here) - but
//! `ClickPlan`'s actual execution of those bundle click variants is itself still a stub
//! ("Bundle operations logged but not fully handled", `click_plan.rs:430`).
//!
//! **Net effect of not wiring this in:** Bedrock clients cannot currently drag items into or
//! out of a bundle via the modern `ItemStackRequestPacket` transaction (a real, pre-existing
//! gap, not something this cleanup pass introduces or regresses - `handle_bundle_request` was
//! never reachable, so leaving it unreachable changes nothing observable).
//!
//! TODO: Once `ClickPlan`'s `Click::LeftBundle`/`LeftBundleFromCursor`/`RightBundle` execution
//! (`click_plan.rs:430`) is completed and `BedrockItemStackRequestTranslator` gains a real
//! `ClickPlan`-based dispatch path, replace `handle_bundle_request` with an actual port of
//! Java's `BundleInventoryTranslator.handleBundle()` and call it from that dispatch path
//! exactly where Java calls it (before generic transaction handling, per
//! `InventoryTranslator.translateRequests()`).

use bedrock_protocol_rs::packet::{ItemStackRequestAction, ItemStackResponse};

use crate::inventory::item_stack::GeyserItemStack;
use crate::session::GeyserSession;

/// Check if a slot data refers to a bundle (dynamic container)
pub fn is_bundle_slot(container_type: &str) -> bool {
    container_type.contains("DynamicContainer") || container_type.contains("Dynamic")
}

/// Check if an item stack is a bundle
pub fn is_bundle_item(stack: &GeyserItemStack) -> bool {
    stack.bundle_data().is_some()
}

/// Handle bundle-related item stack request actions
///
/// Returns Some(response) if the action was handled as a bundle action,
/// None to continue with normal transaction handling.
///
/// Bundle operations use Bedrock's dynamic container slot system (DynamicContainer)
/// which differs from regular inventory slots. This requires translating between
/// Bedrock's bundle slot indices and Java's bundle inventory system using ClickPlan.
///
/// Currently rejects bundle operations as unsupported to prevent inventory desync.
/// Full implementation requires ClickPlan integration with bundle slot translation.
pub fn handle_bundle_request(
    _session: &GeyserSession,
    request_id: i32,
    actions: &[ItemStackRequestAction],
) -> Option<ItemStackResponse> {
    // Check if any action involves a bundle
    for action in actions {
        match action {
            ItemStackRequestAction::Swap { source, destination } => {
                let src_str = format!("{:?}", source.container_name);
                let dst_str = format!("{:?}", destination.container_name);

                if is_bundle_slot(&src_str) || is_bundle_slot(&dst_str) {
                    // Bundle operation detected - rejected (bundle inventory not supported)
                    tracing::debug!(
                        "Bundle swap operation not yet implemented: src={}, dst={}",
                        src_str,
                        dst_str
                    );
                    return Some(ItemStackResponse::error(request_id));
                }
            }
            ItemStackRequestAction::Take { source, destination, .. }
            | ItemStackRequestAction::Place { source, destination, .. } => {
                let src_str = format!("{:?}", source.container_name);
                let dst_str = format!("{:?}", destination.container_name);

                if is_bundle_slot(&src_str) || is_bundle_slot(&dst_str) {
                    // Bundle operation detected - rejected (bundle inventory not supported)
                    tracing::debug!(
                        "Bundle take/place operation not yet implemented: src={}, dst={}",
                        src_str,
                        dst_str
                    );
                    return Some(ItemStackResponse::error(request_id));
                }
            }
            _ => {}
        }
    }

    // Not a bundle operation
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_bundle_slot() {
        assert!(is_bundle_slot("DynamicContainer(5)"));
        assert!(is_bundle_slot("Dynamic"));
        assert!(!is_bundle_slot("Inventory"));
        assert!(!is_bundle_slot("Hotbar"));
    }

    #[test]
    fn test_is_bundle_item() {
        let empty = GeyserItemStack::EMPTY;
        assert!(!is_bundle_item(&empty));

        let regular = GeyserItemStack::new(1, 64);
        assert!(!is_bundle_item(&regular));

        // Bundle would have bundle_data set
        // (tested via bundle_cache tests)
    }
}
