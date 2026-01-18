//! Bundle inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/BundleInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/BundleInventoryTranslator.java
//!
//! Handles bundle inventory interactions for Bedrock clients.
//! Bundles are containers that can hold other items.

use bedrock_protocol_rs::packet::{ItemStackRequestAction, ItemStackResponse};

use crate::inventory::click::{calculate_bundle_weight, capacity_for_item_stack, Click, ClickPlan};
use crate::inventory::item_stack::GeyserItemStack;
use crate::inventory::slot::SlotType;
use crate::session::cache::BundleCache;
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
pub fn handle_bundle_request(
    session: &GeyserSession,
    request_id: i32,
    actions: &[ItemStackRequestAction],
) -> Option<ItemStackResponse> {
    // Find a transfer action involving a bundle
    let mut transfer_action: Option<&ItemStackRequestAction> = None;

    for action in actions {
        match action {
            ItemStackRequestAction::Swap { source, destination } => {
                let src_str = format!("{:?}", source.container_name);
                let dst_str = format!("{:?}", destination.container_name);

                if is_bundle_slot(&src_str) && is_bundle_slot(&dst_str) {
                    // Rearranging within bundle, skip
                    continue;
                }
                // Swap with bundle slot means we're not handling it here
                return None;
            }
            ItemStackRequestAction::Take { source, destination, .. }
            | ItemStackRequestAction::Place { source, destination, .. } => {
                let src_str = format!("{:?}", source.container_name);
                let dst_str = format!("{:?}", destination.container_name);

                let source_is_bundle = is_bundle_slot(&src_str);
                let dest_is_bundle = is_bundle_slot(&dst_str);

                if source_is_bundle && dest_is_bundle {
                    // Rearranging within bundle
                    continue;
                }

                if source_is_bundle || dest_is_bundle {
                    // This is the action we want
                    transfer_action = Some(action);
                } else {
                    // Neither is a bundle
                    return None;
                }
            }
            _ => {
                // Non-transfer action, not a bundle operation
                return None;
            }
        }
    }

    let action = transfer_action?;

    // Get player inventory for click plan
    let player_inv = session.player_inventory().read();
    let cursor = player_inv.cursor().clone();
    let inventory_size = player_inv.size();
    drop(player_inv);

    let session_clone = session as *const GeyserSession;

    let plan = ClickPlan::new(
        cursor.clone(),
        -1, // No crafting grid
        |_| SlotType::Normal,
        |slot| slot + 36, // Hotbar offset
        move |slot| {
            // Safety: we're using this synchronously within this function
            let session = unsafe { &*session_clone };
            let inv = session.player_inventory().read();
            if slot >= 0 && (slot as usize) < inv.size() {
                inv.get_item(slot as usize).clone()
            } else {
                GeyserItemStack::EMPTY
            }
        },
    );

    match action {
        ItemStackRequestAction::Place { count, source, destination }
        | ItemStackRequestAction::Take { count, source, destination } => {
            let src_str = format!("{:?}", source.container_name);
            let dst_str = format!("{:?}", destination.container_name);

            if is_bundle_slot(&dst_str) {
                // Placing into bundle
                handle_place_into_bundle(
                    session,
                    request_id,
                    plan,
                    source.slot as i32,
                    *count,
                    &src_str,
                    inventory_size,
                )
            } else {
                // Taking from bundle
                handle_take_from_bundle(
                    session,
                    request_id,
                    plan,
                    source.slot as usize,
                    destination.slot as i32,
                    &dst_str,
                    inventory_size,
                )
            }
        }
        _ => None,
    }
}

/// Handle placing items into a bundle
fn handle_place_into_bundle<GetSlotType, GetHotbarOffset, GetItem>(
    session: &GeyserSession,
    request_id: i32,
    mut plan: ClickPlan<GetSlotType, GetHotbarOffset, GetItem>,
    source_slot: i32,
    count: u8,
    source_container: &str,
    inventory_size: usize,
) -> Option<ItemStackResponse>
where
    GetSlotType: Fn(i32) -> SlotType,
    GetHotbarOffset: Fn(i32) -> i32,
    GetItem: Fn(i32) -> GeyserItemStack,
{
    // Check if source is cursor
    let source_is_cursor = source_container.contains("Cursor");

    // Get player inventory
    let player_inv = session.player_inventory().read();
    let cursor = player_inv.cursor().clone();
    let cursor_bundle_id = cursor.bundle_id();

    if cursor_bundle_id >= 0 {
        // Cursor is a bundle - we're picking up an item into the bundle we're holding
        let source_item = if source_is_cursor {
            drop(player_inv);
            return reject_request(request_id);
        } else {
            player_inv.get_item(source_slot as usize)
        };

        if source_item.is_empty() {
            drop(player_inv);
            return reject_request(request_id);
        }

        // Check capacity
        let contents = cursor.bundle_data()?.contents();
        let weight = calculate_bundle_weight(contents);
        let allowed =
            capacity_for_item_stack(&weight, &source_item).min((source_item.amount() as usize).try_into().unwrap());

        if count as i32 != allowed {
            tracing::debug!(
                "Bundle capacity mismatch: requested {}, allowed {}",
                count,
                allowed
            );
            drop(player_inv);
            return reject_request(request_id);
        }

        drop(player_inv);

        plan.add(Click::LeftBundleFromCursor, source_slot);
        plan.begin_execution();

        // Execute the click plan via Java packets
        let clicks = plan.planned_clicks();
        let player_inv = session.player_inventory().read();
        let state_id = player_inv.state_id();
        drop(player_inv);
        session.execute_click_plan(0, state_id, &clicks, plan.desired_bundle_slot());

        tracing::debug!(
            "Bundle insert from cursor: {} items at slot {}",
            count,
            source_slot
        );

        return accept_request(request_id);
    }

    // Otherwise, find the bundle in the inventory
    for java_slot in 0..inventory_size {
        let bundle = player_inv.get_item(java_slot);
        let bundle_id = bundle.bundle_id();

        if bundle_id < 0 {
            continue;
        }

        // Found a bundle - insert the item into it
        let source_item = if source_is_cursor {
            cursor.clone()
        } else {
            player_inv.get_item(source_slot as usize).clone()
        };

        if source_item.is_empty() {
            drop(player_inv);
            return reject_request(request_id);
        }

        // Check capacity
        let contents = bundle.bundle_data()?.contents();
        let weight = calculate_bundle_weight(contents);
        let allowed =
            capacity_for_item_stack(&weight, &source_item).min((source_item.amount() as usize).try_into().unwrap());

        if count as i32 != allowed {
            tracing::debug!(
                "Bundle capacity mismatch: requested {}, allowed {}",
                count,
                allowed
            );
            drop(player_inv);
            return reject_request(request_id);
        }

        drop(player_inv);

        // If source isn't cursor, pick it up first
        if !source_is_cursor {
            plan.add(Click::Left, source_slot);
        }

        plan.add(Click::LeftBundle, java_slot as i32);

        // If we didn't consume all, put the rest back
        if (allowed as i32) < source_item.amount() && !source_is_cursor {
            plan.add(Click::Left, source_slot);
        }

        plan.begin_execution();

        // Execute the click plan via Java packets
        let clicks = plan.planned_clicks();
        let player_inv = session.player_inventory().read();
        let state_id = player_inv.state_id();
        drop(player_inv);
        session.execute_click_plan(0, state_id, &clicks, plan.desired_bundle_slot());

        tracing::debug!(
            "Bundle insert: {} items from slot {} into bundle at slot {}",
            count,
            source_slot,
            java_slot
        );

        return accept_request(request_id);
    }

    drop(player_inv);
    reject_request(request_id)
}

/// Handle taking items from a bundle
fn handle_take_from_bundle<GetSlotType, GetHotbarOffset, GetItem>(
    session: &GeyserSession,
    request_id: i32,
    mut plan: ClickPlan<GetSlotType, GetHotbarOffset, GetItem>,
    bundle_slot_index: usize,
    dest_slot: i32,
    dest_container: &str,
    inventory_size: usize,
) -> Option<ItemStackResponse>
where
    GetSlotType: Fn(i32) -> SlotType,
    GetHotbarOffset: Fn(i32) -> i32,
    GetItem: Fn(i32) -> GeyserItemStack,
{
    let dest_is_cursor = dest_container.contains("Cursor");

    // Get player inventory
    let player_inv = session.player_inventory().read();
    let cursor = player_inv.cursor().clone();

    // Check if cursor is empty (required for extraction)
    if !cursor.is_empty() && !is_bundle_item(&cursor) {
        tracing::debug!("Cannot extract from bundle - cursor not empty");
        drop(player_inv);
        return reject_request(request_id);
    }

    // Check if cursor is the bundle
    let cursor_bundle_id = cursor.bundle_id();
    if cursor_bundle_id >= 0 {
        // Extracting from bundle we're holding
        let contents = cursor.bundle_data()?.contents();
        if contents.is_empty() {
            drop(player_inv);
            return reject_request(request_id);
        }

        // Convert Bedrock slot to Java slot (reversed order)
        let java_slot = BundleCache::platform_convert_slot(contents.len(), bundle_slot_index);
        plan.set_desired_bundle_slot(java_slot);

        drop(player_inv);

        let dest_java_slot = if dest_is_cursor { -1 } else { dest_slot };

        plan.add(Click::RightBundle, dest_java_slot);
        plan.begin_execution();

        // Execute the click plan via Java packets
        let clicks = plan.planned_clicks();
        let player_inv = session.player_inventory().read();
        let state_id = player_inv.state_id();
        drop(player_inv);
        session.execute_click_plan(0, state_id, &clicks, plan.desired_bundle_slot());

        tracing::debug!(
            "Bundle extract from cursor bundle slot {} to slot {}",
            java_slot,
            dest_slot
        );

        return accept_request(request_id);
    }

    // Find the bundle in inventory
    for java_slot in 0..inventory_size {
        let bundle = player_inv.get_item(java_slot);
        let bundle_id = bundle.bundle_id();

        if bundle_id < 0 {
            continue;
        }

        let contents = bundle.bundle_data()?.contents();
        if bundle_slot_index >= contents.len() {
            drop(player_inv);
            return reject_request(request_id);
        }

        // Convert slot index
        let java_bundle_slot = BundleCache::platform_convert_slot(contents.len(), bundle_slot_index);
        plan.set_desired_bundle_slot(java_bundle_slot);

        // Get extracted item for stacking check
        let extracted = contents[java_bundle_slot].clone();

        drop(player_inv);

        plan.add(Click::RightBundle, java_slot as i32);

        // If destination isn't cursor, move there
        if !dest_is_cursor {
            let player_inv = session.player_inventory().read();
            let dest_item = player_inv.get_item(dest_slot as usize);

            // Check if destination is compatible
            if !dest_item.is_empty() {
                if !crate::inventory::item_stack::can_stack(&extracted, &dest_item) {
                    return reject_request(request_id);
                }
            }
            drop(player_inv);

            plan.add(Click::Left, dest_slot);
        }

        plan.begin_execution();

        // Execute the click plan via Java packets
        let clicks = plan.planned_clicks();
        let player_inv = session.player_inventory().read();
        let state_id = player_inv.state_id();
        drop(player_inv);
        session.execute_click_plan(0, state_id, &clicks, plan.desired_bundle_slot());

        tracing::debug!(
            "Bundle extract from slot {} bundle slot {} to {}",
            java_slot,
            java_bundle_slot,
            dest_slot
        );

        return accept_request(request_id);
    }

    drop(player_inv);
    reject_request(request_id)
}

/// Create a success response for a request
fn accept_request(request_id: i32) -> Option<ItemStackResponse> {
    Some(ItemStackResponse::success(request_id, vec![]))
}

/// Create a failure response for a request
fn reject_request(request_id: i32) -> Option<ItemStackResponse> {
    Some(ItemStackResponse::error(request_id))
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
