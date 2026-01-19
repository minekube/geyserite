//! Bundle inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/BundleInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/BundleInventoryTranslator.java
//!
//! Handles bundle inventory interactions for Bedrock clients.
//! Bundles are containers that can hold other items.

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
/// TODO: Implement bundle handling using ClickPlan.
/// Bundle operations require special handling because they involve
/// the dynamic container slot system which differs from regular inventory slots.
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
                    // Bundle operation detected - reject for now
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
                    // Bundle operation detected - reject for now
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
