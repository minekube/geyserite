//! Bedrock lectern update translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockLecternUpdateTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockLecternUpdateTranslator.java
//!
//! Handles lectern page turns from Bedrock clients.

use crate::inventory::InventoryHolderRef;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::inventory_utils;

/// Bedrock lectern update packet
#[derive(Debug, Clone)]
pub struct ServerboundLecternUpdatePacket {
    /// Current page
    pub page: u8,
    /// Total pages
    pub total_pages: u8,
    /// Block position X
    pub block_x: i32,
    /// Block position Y
    pub block_y: i32,
    /// Block position Z
    pub block_z: i32,
    /// Drop the book
    pub drop_book: bool,
}

/// Translator for Bedrock lectern update packets
///
/// Used to translate moving pages, or closing the inventory.
pub struct BedrockLecternUpdateTranslator;

impl PacketTranslator<ServerboundLecternUpdatePacket> for BedrockLecternUpdateTranslator {
    fn translate(&self, session: &GeyserSession, packet: ServerboundLecternUpdatePacket) {
        let _turn = session.inventory_turn();
        // Bedrock wants to either move a page or exit
        let lectern = session.open_inventory().filter(|open| open.inventory().is_lectern());
        let Some(holder) = lectern else {
            tracing::debug!("Expected lectern but it wasn't open!");
            return;
        };
        let (java_id, current_page, max_pages, real_block) = {
            let inventory = holder.inventory();
            (
                inventory.java_id(),
                inventory.lectern_page(),
                inventory.lectern_max_pages(),
                inventory.is_using_real_block(),
            )
        };

        // This also forces requested pages to be sequential
        // This is 25 for showing page 49/50, and 50 for 99/100
        let requested_page = i32::from(packet.page);
        let page = constrained_lectern_page(current_page, requested_page, max_pages);

        if current_page == requested_page {
            // The same page means Bedrock is closing the window
            let holder = InventoryHolderRef::Container(holder);
            inventory_utils::send_java_container_close(session, &holder);
            inventory_utils::close_inventory(session, Some(&holder), false);
        } else if current_page != page {
            // Each "page" Bedrock gives to us actually represents two pages (think opening a book
            // and seeing two pages)
            // Each "page" on Java is just one page (think a spiral notebook folded back to only
            // show one page)
            let new_java_page = page * 2;
            let current_java_page = current_page * 2;

            // Since a fake lectern is not actually a real lectern... the Java server won't
            // respond to our requests.
            if !real_block {
                holder.update_property(session, 0, new_java_page);
                return;
            }

            // Java has the option to specify exact page numbers by adding 100 to the number, but
            // the button id is a byte when transmitted over the network and therefore this stops
            // us at 128
            let button = if new_java_page > current_java_page { 2 } else { 1 };
            for _ in 0..(new_java_page - current_java_page).abs() {
                session.send_container_button_click(java_id, button);
            }
        }
    }
}

/// Clamp Bedrock lectern requests to one adjacent spread and to the current book's bounds.
fn constrained_lectern_page(current_page: i32, requested_page: i32, max_pages: i32) -> i32 {
    constrain(
        constrain(requested_page, current_page - 1, current_page + 1),
        0,
        max_pages,
    )
}

/// Exact integer behavior of Java's `MathUtils.constrain`, including when bounds cross.
fn constrain(mut value: i32, min: i32, max: i32) -> i32 {
    if value > max {
        value = max;
    }
    if value < min {
        value = min;
    }
    value
}

impl BedrockLecternUpdateTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockLecternUpdateTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constrains_page_turns_to_one_spread() {
        assert_eq!(constrained_lectern_page(25, 49, 50), 26);
        assert_eq!(constrained_lectern_page(25, 0, 50), 24);
        assert_eq!(constrained_lectern_page(0, 255, 50), 1);
    }

    #[test]
    fn clamps_requests_to_the_book_bounds() {
        assert_eq!(constrained_lectern_page(50, 51, 50), 50);
        assert_eq!(constrained_lectern_page(0, 1, 0), 0);
    }
}
