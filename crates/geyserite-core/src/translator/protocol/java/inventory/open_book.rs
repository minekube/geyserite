//! Java open book translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaOpenBookTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaOpenBookTranslator.java
//!
//! Handles opening written books and book & quill items.
//! Uses a virtual lectern workaround since Bedrock doesn't support holding books.

use crate::inventory::ContainerType;
use crate::inventory::item_stack::GeyserItemStack;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::inventory_utils;

/// Hand that holds the book
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hand {
    /// Main hand
    MainHand,
    /// Off hand
    OffHand,
}

/// Java open book packet
#[derive(Debug, Clone)]
pub struct ClientboundOpenBookPacket {
    /// Which hand holds the book
    pub hand: Hand,
}

/// Fake lectern window ID used for virtual book display
///
/// Unlike other fake inventories that rely on placing blocks in the world,
/// the virtual lectern workaround for books isn't triggered the same way.
/// Specifically, we don't get a window id from the server - hence, we use our own!
pub const FAKE_LECTERN_WINDOW_ID: i32 = -69;

/// Translator for Java open book packets
pub struct JavaOpenBookTranslator;

impl PacketTranslator<ClientboundOpenBookPacket> for JavaOpenBookTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundOpenBookPacket) {
        // Get the item in the specified hand
        let player_inv = session.player_inventory().read();
        let item: GeyserItemStack = match packet.hand {
            Hand::MainHand => player_inv.item_in_hand().clone(),
            Hand::OffHand => player_inv.offhand().clone(),
        };
        drop(player_inv); // Release lock early

        if item.is_empty() {
            tracing::warn!("Open book requested but no item in hand");
            return;
        }

        // The item should have book content (WRITABLE_BOOK_CONTENT or WRITTEN_BOOK_CONTENT)
        // We trust the server sent a valid item - additional validation would add overhead

        // Close any currently open inventory
        {
            let open_inv = session.open_inventory();
            if let Some(ref holder) = *open_inv {
                let java_id = holder.java_id();
                drop(open_inv);
                // Re-acquire lock for send_java_container_close
                let open_inv2 = session.open_inventory();
                if let Some(ref h) = *open_inv2 {
                    inventory_utils::send_java_container_close(session, h);
                }
                drop(open_inv2);
                inventory_utils::close_inventory(session, java_id, true);
            }
        }

        // Close any open forms
        if session.form_cache().has_form_open() {
            session.close_form();
        }

        // Get the lectern inventory translator
        let registry = session.inventory_translator_registry();
        let translator = registry.get(Some(ContainerType::Lectern));

        // Create a virtual lectern inventory to display the book
        // Unlike physical lecterns, this doesn't place a block in the world
        let mut container = translator.create_inventory(
            session,
            String::new(),
            FAKE_LECTERN_WINDOW_ID,
            ContainerType::Lectern,
        );

        // Set the book in the lectern's slot. This is a virtual lectern (no real block in the
        // world), matching Java's `LecternContainer#setVirtualLecternBook`.
        //
        // Note: `is_virtual_lectern` was previously never set anywhere in this port (a
        // pre-existing gap discovered while porting GeyserMC/Geyser@95d5b390b - "fix: lecterns")
        // which also broke virtual lectern page turning in `BedrockLecternUpdateTranslator`
        // (it reads this flag too).
        container.set_virtual_lectern(true);
        container.set_item(0, item);

        // Open the inventory using session's method
        session.open_new_inventory(container, translator);

        tracing::debug!("Opening book with virtual lectern workaround (window_id={})", FAKE_LECTERN_WINDOW_ID);
    }
}

impl JavaOpenBookTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaOpenBookTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundOpenBookPacket {
            hand: Hand::MainHand,
        };
        assert_eq!(packet.hand, Hand::MainHand);
    }

    #[test]
    fn test_offhand() {
        let packet = ClientboundOpenBookPacket {
            hand: Hand::OffHand,
        };
        assert_eq!(packet.hand, Hand::OffHand);
    }
}
