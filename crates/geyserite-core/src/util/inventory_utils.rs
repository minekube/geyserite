//! Inventory utility functions
//!
//! Ported from: org/geysermc/geyser/util/InventoryUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/InventoryUtils.java
//!
//! Contains helper functions for inventory management including opening,
//! closing, and updating inventories.

use std::sync::atomic::Ordering;

use crate::inventory::{InventoryHolder, GeyserItemStack};
use crate::session::GeyserSession;

/// Stores the last used recipe network ID.
///
/// Since 1.16.200 (and for server-authoritative inventories),
/// each recipe needs a unique network ID (or else in .200 the client crashes).
pub static LAST_RECIPE_NET_ID: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(1);

/// An arbitrary, negative long used to delay the opening of virtual inventories
/// until the client is likely ready for it.
///
/// The BedrockNetworkStackLatencyTranslator will call `open_pending_inventory`,
/// which would finish opening the inventory.
pub const MAGIC_VIRTUAL_INVENTORY_HACK: i64 = -9876543210;

/// The main entrypoint to open an inventory.
///
/// It will mark inventories as pending when the client isn't ready to
/// open the new inventory yet.
///
/// Based on InventoryUtils.openInventory() from Java Geyser.
pub fn open_inventory(session: &GeyserSession, holder: &InventoryHolder) {
    // Check if we should set the inventory as pending
    let should_set_pending = session.is_closing_inventory()
        || !session.is_upstream_initialized()
        || session.pending_or_current_bedrock_inventory_id() != -1;

    if should_set_pending {
        // Wait for close confirmation from client before opening the new inventory.
        // Handled in BedrockContainerCloseTranslator
        // or - client hasn't yet loaded in; wait until inventory is shown
        holder.set_pending(true);
        tracing::debug!(
            "Inventory set pending: closing_inv={}, pending_inv_id={}",
            session.is_closing_inventory(),
            session.pending_or_current_bedrock_inventory_id()
        );
        return;
    }

    display_inventory(session, holder);
}

/// Called when the Bedrock client is ready to open a pending inventory.
///
/// Due to the nature of possible changes in the delayed time, this method
/// also re-checks for changes that might have occurred in the time.
/// For example, a queued virtual inventory might be "outdated", so we
/// wouldn't open it.
///
/// Based on InventoryUtils.openPendingInventory() from Java Geyser.
pub fn open_pending_inventory(session: &GeyserSession) {
    let open_inv = session.open_inventory();

    let has_inventory = open_inv.is_some();
    if !has_inventory {
        session.set_pending_or_current_bedrock_inventory_id(-1);
        tracing::debug!("No pending inventory, not opening an inventory!");
        return;
    }

    let holder = open_inv.as_ref().unwrap();
    let bedrock_id = holder.bedrock_id();
    let pending_id = session.pending_or_current_bedrock_inventory_id();

    // Current inventory isn't null! Let's see if we need to open it.
    if bedrock_id == pending_id {
        // Don't re-open an inventory that is already open
        if !holder.is_pending() && holder.inventory().is_displayed() {
            tracing::debug!(
                "Container with id {} is not pending and already displayed!",
                bedrock_id
            );
            return;
        }

        tracing::debug!(
            "Attempting to open currently delayed inventory with matching bedrock id! {}",
            bedrock_id
        );
        open_and_update_inventory(session, holder);
        return;
    }

    tracing::debug!("Opening current pending inventory!");
    display_inventory(session, holder);
}

/// Prepares and displays the current inventory.
///
/// If necessary, it will queue the opening of virtual inventories.
///
/// Based on InventoryUtils.displayInventory() from Java Geyser.
pub fn display_inventory(session: &GeyserSession, holder: &InventoryHolder) {
    if holder.prepare_inventory(session) {
        session.set_pending_or_current_bedrock_inventory_id(holder.bedrock_id());

        if holder.requires_opening_delay(session) {
            holder.set_pending(true);

            // Send NetworkStackLatencyPacket with magic timestamp
            use bedrock_protocol_rs::packet::NetworkStackLatencyPacket;
            let latency_packet = NetworkStackLatencyPacket {
                timestamp: MAGIC_VIRTUAL_INVENTORY_HACK,
                needs_response: true, // Server-initiated, expects client response
            };
            session.send_packet(&latency_packet);

            tracing::debug!("Queuing virtual inventory");
        } else {
            open_and_update_inventory(session, holder);
        }
    } else {
        // Can occur if we e.g. did not find a spot to put a fake container in
        session.set_pending_or_current_bedrock_inventory_id(-1);
        send_java_container_close(session, holder);
        session.close_inventory();
    }
}

/// Opens and updates an inventory
///
/// Based on InventoryUtils.openAndUpdateInventory() from Java Geyser.
pub fn open_and_update_inventory(session: &GeyserSession, holder: &InventoryHolder) {
    holder.open_inventory(session);
    holder.update_inventory(session);
}

/// Send a container close packet to the Java server
///
/// Based on InventoryUtils.sendJavaContainerClose() from Java Geyser.
pub fn send_java_container_close(session: &GeyserSession, holder: &InventoryHolder) {
    let inventory = holder.inventory();
    if inventory.should_confirm_container_close() {
        let java_id = inventory.java_id();
        session.send_container_close(java_id);
        tracing::debug!("Sent Java container close for id {}", java_id);
    }
}

/// Update the cursor item on the Bedrock client
///
/// Based on InventoryUtils.updateCursor() from Java Geyser.
pub fn update_cursor(session: &GeyserSession) {
    use bedrock_protocol_rs::packet::InventorySlotPacket;
    use crate::translator::item::ItemTranslator;

    // Container ID for UI is 124 (ContainerId.UI)
    const CONTAINER_ID_UI: u32 = 124;

    let cursor = session.player_inventory().read().cursor().clone();
    let bedrock_item = ItemTranslator::translate_to_bedrock(session, &cursor);

    let cursor_packet = InventorySlotPacket::new(CONTAINER_ID_UI, 0, bedrock_item.to_item_data());
    session.send_packet(&cursor_packet);
}

/// Closes the inventory that matches the java id.
///
/// Based on InventoryUtils.closeInventory() from Java Geyser.
pub fn close_inventory(session: &GeyserSession, java_id: i32, confirm: bool) {
    // Clear cursor
    session.player_inventory().write().set_cursor(GeyserItemStack::EMPTY);
    update_cursor(session);

    // Check if this is the open inventory
    let matches = {
        let open = session.open_inventory();
        if let Some(ref holder) = *open {
            holder.java_id() == java_id || java_id == 0
        } else {
            false
        }
    };

    if matches {
        // Get the holder and close it
        let open = session.open_inventory();
        if let Some(ref holder) = *open {
            // IMPORTANT: this check must run *before* `holder.close_inventory(...)`, not after.
            // Some translators (e.g. lecterns, since GeyserMC/Geyser@95d5b390b) reset
            // `closing_inventory` to false as part of their own `close_inventory`, since
            // Bedrock never sends a confirming ContainerClosePacket for them. If we computed
            // `should_wait`/set `closing_inventory` afterwards, we could clobber that reset back
            // to `true`, and it would then never get reset again - permanently blocking any
            // future inventory from opening.
            let should_wait = confirm && holder.inventory().is_displayed() && !holder.is_pending();
            if should_wait {
                session.set_closing_inventory(true);
            }

            holder.close_inventory(session, confirm);

            tracing::debug!(
                "Closed inventory: java_id={}, bedrock_id={}, waiting_on_confirm={}",
                holder.java_id(),
                holder.bedrock_id(),
                should_wait
            );
        }
        drop(open);
        session.close_inventory();
    }
}

/// Check if an item stack represents air or has no count
pub fn is_empty(item: &GeyserItemStack) -> bool {
    item.is_empty() || item.amount() <= 0
}

/// Get the next recipe network ID
pub fn next_recipe_net_id() -> i32 {
    LAST_RECIPE_NET_ID.fetch_add(1, Ordering::SeqCst)
}

/// Reset the recipe network ID counter
pub fn reset_recipe_net_id() {
    LAST_RECIPE_NET_ID.store(1, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_magic_constant() {
        assert_eq!(MAGIC_VIRTUAL_INVENTORY_HACK, -9876543210);
    }

    #[test]
    fn test_recipe_net_id() {
        // Reset first
        reset_recipe_net_id();
        assert_eq!(next_recipe_net_id(), 1);
        assert_eq!(next_recipe_net_id(), 2);
        assert_eq!(next_recipe_net_id(), 3);
    }
}
