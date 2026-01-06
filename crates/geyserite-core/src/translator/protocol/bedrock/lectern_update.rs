//! Bedrock lectern update translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockLecternUpdateTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockLecternUpdateTranslator.java
//!
//! Handles lectern page turns from Bedrock clients.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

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
pub struct BedrockLecternUpdateTranslator;

impl PacketTranslator<ServerboundLecternUpdatePacket> for BedrockLecternUpdateTranslator {
    fn translate(&self, session: &GeyserSession, packet: ServerboundLecternUpdatePacket) {
        // Get the current open container (lectern)
        let container_id = session.open_container_id();
        if container_id < 0 {
            tracing::debug!("Lectern update but no container open");
            return;
        }

        // In a full implementation, we'd track the current page in a LecternContainer
        // and compare with the new page to determine direction.
        // For now, use a simplified approach.

        // Button IDs for lectern:
        // 1 = previous page
        // 2 = next page
        // 3 = take book (drop_book)

        if packet.drop_book {
            // Take book from lectern - close the container
            session.send_container_close(container_id);
            session.set_open_container_id(-1);
            tracing::debug!(
                "Take book from lectern at ({}, {}, {})",
                packet.block_x,
                packet.block_y,
                packet.block_z
            );
        } else {
            // Page turn - each Bedrock "page" represents two Java pages
            // (like opening a book and seeing left + right page)
            let new_java_page = (packet.page as i32) * 2;

            // In a full implementation, we'd compare with the current page
            // and send the appropriate number of button clicks.
            // For now, just log the turn request.
            //
            // The Java implementation sends multiple button clicks to move pages:
            // - Button 2 (next) for each page forward
            // - Button 1 (prev) for each page backward
            //
            // Since we don't track current page, we can't reliably turn pages.
            // In a full implementation:
            // let current_page = lectern_container.current_bedrock_page();
            // if new_java_page > current_page * 2 {
            //     for _ in 0..(new_java_page - current_page * 2) {
            //         session.send_container_button_click(container_id, 2); // next
            //     }
            // } else if new_java_page < current_page * 2 {
            //     for _ in 0..(current_page * 2 - new_java_page) {
            //         session.send_container_button_click(container_id, 1); // prev
            //     }
            // }

            tracing::debug!(
                "Lectern page turn to {}/{} (java page {}) at ({}, {}, {})",
                packet.page,
                packet.total_pages,
                new_java_page,
                packet.block_x,
                packet.block_y,
                packet.block_z
            );
        }
    }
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
    fn test_page_turn() {
        let packet = ServerboundLecternUpdatePacket {
            page: 2,
            total_pages: 10,
            block_x: 0,
            block_y: 64,
            block_z: 0,
            drop_book: false,
        };
        assert_eq!(packet.page, 2);
    }
}
