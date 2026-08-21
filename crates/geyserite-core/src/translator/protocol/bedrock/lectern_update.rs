//! Bedrock lectern update translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockLecternUpdateTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockLecternUpdateTranslator.java
//!
//! Handles lectern page turns from Bedrock clients.

use crate::inventory::ContainerType;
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
        // Get the open inventory holder
        let inventory_guard = session.open_inventory();
        let holder = match inventory_guard.as_ref() {
            Some(h) => h,
            None => {
                tracing::debug!("Lectern update but no inventory open");
                return;
            }
        };

        // Verify it's a lectern
        {
            let inventory = holder.inventory();
            if inventory.container_type() != Some(ContainerType::Lectern) {
                tracing::debug!("Expected lectern but it wasn't open!");
                return;
            }
        }

        let java_id = holder.java_id();
        let current_bedrock_page = holder.inventory().lectern_page();
        let requested_page = packet.page as i32;
        let page = constrained_lectern_page(
            current_bedrock_page,
            requested_page,
            holder.inventory().lectern_max_pages(),
        );
        let is_virtual = holder.inventory().is_virtual_lectern();

        // Button IDs for lectern:
        // 1 = previous page
        // 2 = next page

        if current_bedrock_page == requested_page {
            // Same page means Bedrock is closing the window
            inventory_utils::send_java_container_close(session, holder);
            drop(inventory_guard);
            inventory_utils::close_inventory(session, java_id, false);

            tracing::debug!(
                "Lectern closed at ({}, {}, {})",
                packet.block_x,
                packet.block_y,
                packet.block_z
            );
        } else if current_bedrock_page == page {
            // The requested page was clamped back to the current page, so do nothing.
        } else {
            // Page turn - each Bedrock "page" represents two Java pages
            // (like opening a book and seeing left + right page)
            let new_java_page = page * 2;
            let current_java_page = current_bedrock_page * 2;

            // For virtual lecterns (from player inventory), just update the property
            // since there's no actual lectern block to interact with
            if is_virtual {
                holder.update_property(session, 0, new_java_page);
                holder.inventory().set_lectern_page(page);
                tracing::debug!(
                    "Virtual lectern page turn to {} (java page {})",
                    page,
                    new_java_page
                );
                return;
            }

            // Send button clicks to navigate to the new page
            // Java has the option to specify exact page numbers by adding 100 to the number,
            // but buttonId is a byte when transmitted over the network so this stops at 128.
            // Instead, we send individual clicks.
            if new_java_page > current_java_page {
                // Moving forward
                for _ in current_java_page..new_java_page {
                    session.send_container_button_click(java_id, 2); // next page
                }
            } else {
                // Moving backward
                for _ in new_java_page..current_java_page {
                    session.send_container_button_click(java_id, 1); // previous page
                }
            }

            // Update tracked page
            holder.inventory().set_lectern_page(page);

            tracing::debug!(
                "Lectern page turn from {} to {}/{} (java {} -> {}) at ({}, {}, {})",
                current_bedrock_page,
                page,
                packet.total_pages,
                current_java_page,
                new_java_page,
                packet.block_x,
                packet.block_y,
                packet.block_z
            );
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
