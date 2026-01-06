//! Java open book translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaOpenBookTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaOpenBookTranslator.java
//!
//! Handles opening written books and book & quill items.
//! Uses a virtual lectern workaround since Bedrock doesn't support holding books.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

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
pub const FAKE_LECTERN_WINDOW_ID: i32 = -69;

/// Translator for Java open book packets
pub struct JavaOpenBookTranslator;

impl PacketTranslator<ClientboundOpenBookPacket> for JavaOpenBookTranslator {
    fn translate(&self, _session: &GeyserSession, packet: ClientboundOpenBookPacket) {
        // Get the item in the specified hand
        let item: Option<()> = match packet.hand {
            Hand::MainHand => {
                // TODO: session.player_inventory().item_in_hand()
                None
            }
            Hand::OffHand => {
                // TODO: session.player_inventory().offhand()
                None
            }
        };

        if item.is_none() {
            tracing::debug!("Open book requested but no item in hand (TODO: implement)");
            // TODO: Actually check for item and process book opening
        }

        // Check if this book was already opened normally by the client
        // TODO: if item.item_data(session) == session.current_book() {
        //     session.set_current_book(None);
        //     return;
        // }

        // The item needs to have book content components:
        // - WRITABLE_BOOK_CONTENT (book & quill)
        // - WRITTEN_BOOK_CONTENT (written book)
        // TODO: Check for these components

        // Close any currently open inventory
        // TODO: if let Some(holder) = session.inventory_holder() {
        //     InventoryUtils::send_java_container_close(holder);
        //     InventoryUtils::close_inventory(session, holder, true);
        // }

        // Close any open forms
        // TODO: if session.has_form_open() {
        //     session.close_form();
        // }

        // Create a virtual lectern inventory to display the book
        // Unlike physical lecterns, this doesn't place a block in the world
        // TODO: Create LecternContainer with FAKE_LECTERN_WINDOW_ID
        // TODO: container.set_virtual_lectern_book(item, session)
        // TODO: InventoryUtils::open_inventory(holder)

        tracing::debug!("Opening book with virtual lectern workaround");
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
