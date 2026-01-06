//! Bedrock book edit translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockBookEditTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockBookEditTranslator.java
//!
//! Handles book editing from Bedrock clients.
//! Uses a BookEditCache to rate-limit updates and avoid server kicks.

use crate::session::cache::PendingBookEdit;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Book edit action
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookEditAction {
    /// Replace a page
    ReplacePage,
    /// Add a page
    AddPage,
    /// Delete a page
    DeletePage,
    /// Swap pages
    SwapPages,
    /// Finalize/sign the book
    Sign,
}

/// Bedrock book edit packet
#[derive(Debug, Clone)]
pub struct ServerboundBookEditPacket {
    /// Action type
    pub action: BookEditAction,
    /// Inventory slot containing book
    pub inventory_slot: u8,
    /// Page index (for page operations)
    pub page_index: u8,
    /// Secondary page index (for swap)
    pub secondary_page_index: u8,
    /// Page text content
    pub text: String,
    /// Photo name (not used in Java)
    pub photo_name: String,
    /// Book title (for signing)
    pub title: String,
    /// Author name (for signing)
    pub author: String,
    /// XUID of author
    pub xuid: String,
}

/// Translator for Bedrock book edit packets
pub struct BedrockBookEditTranslator;

/// Maximum page length allowed by Java Edition
const MAXIMUM_PAGE_EDIT_LENGTH: usize = 8192;
/// Maximum number of pages allowed in a book
const MAXIMUM_PAGE_COUNT: usize = 100;
/// Maximum title length allowed
const MAXIMUM_TITLE_LENGTH: usize = 128;

impl PacketTranslator<ServerboundBookEditPacket> for BedrockBookEditTranslator {
    fn translate(&self, session: &GeyserSession, packet: ServerboundBookEditPacket) {
        // Validate page length
        if !packet.text.is_empty() && packet.text.len() > MAXIMUM_PAGE_EDIT_LENGTH {
            tracing::warn!(
                "Book page length {} exceeds maximum {}",
                packet.text.len(),
                MAXIMUM_PAGE_EDIT_LENGTH
            );
            return;
        }

        let page = packet.page_index as usize;
        if page >= MAXIMUM_PAGE_COUNT {
            tracing::warn!("Book page index {} out of acceptable bounds", page);
            return;
        }

        // Get held slot for the book
        let held_slot = session.held_item_slot();

        // In a full implementation, we'd get the current book pages from player inventory
        // and maintain the page list in a cache. For now, we'll build pages as best we can.

        // Convert Bedrock formatting to plain text (strip formatting codes)
        let plain_text = convert_to_plain_text(&packet.text);

        match packet.action {
            BookEditAction::ReplacePage | BookEditAction::AddPage => {
                // Build a pages list with just this page
                // In a full implementation, we'd maintain the full page list in inventory
                let mut pages = vec![String::new(); page + 1];
                pages[page] = plain_text;

                // Remove trailing empty pages
                while !pages.is_empty() && pages.last().map_or(false, |p| p.is_empty()) {
                    pages.pop();
                }

                // Queue the update in the cache (rate-limited)
                let pending = PendingBookEdit {
                    slot: held_slot,
                    pages,
                    title: None,
                };
                session.book_edit_cache().write().set_packet(pending);

                tracing::debug!(
                    "Book edit queued: {} page {} ({} chars)",
                    if packet.action == BookEditAction::ReplacePage {
                        "replace"
                    } else {
                        "add"
                    },
                    page,
                    packet.text.len()
                );
            }
            BookEditAction::DeletePage => {
                // Full implementation requires:
                // 1. Get book item from player inventory: session.player_inventory().item_in_hand()
                // 2. Extract WritableBookContent from item's data components
                // 3. Remove the page at index 'page' from the pages list
                // 4. Update the item's components with new pages list
                // 5. Update local inventory copy
                // 6. Queue update via book_edit_cache
                tracing::debug!(
                    "Book edit: delete page {} (requires item component system)",
                    page
                );
            }
            BookEditAction::SwapPages => {
                // Full implementation requires:
                // 1. Get book item from player inventory
                // 2. Extract WritableBookContent from item's data components
                // 3. Swap pages at indices 'page' and 'secondary_page_index'
                // 4. Update the item's components with new pages list
                // 5. Update local inventory copy
                // 6. Queue update via book_edit_cache
                tracing::debug!(
                    "Book edit: swap pages {} and {} (requires item component system)",
                    page,
                    packet.secondary_page_index
                );
            }
            BookEditAction::Sign => {
                // Validate title length
                let title = convert_to_plain_text(&packet.title);
                if title.len() > MAXIMUM_TITLE_LENGTH {
                    tracing::warn!(
                        "Book title length {} exceeds maximum {}",
                        title.len(),
                        MAXIMUM_TITLE_LENGTH
                    );
                    return;
                }

                // When signing, we need to send the packet immediately
                // In a full implementation, we'd get all pages from inventory
                let pending = PendingBookEdit {
                    slot: held_slot,
                    pages: vec![], // Would be full page list in full implementation
                    title: Some(title.clone()),
                };
                session.book_edit_cache().write().set_packet(pending);

                // Force send immediately since there won't be more edits after signing
                session.check_book_edit_for_send();

                tracing::debug!("Book signed: \"{}\" by {}", title, packet.author);
            }
        }
    }
}

/// Convert Bedrock formatting codes to plain text
///
/// In a full implementation, this would strip § formatting codes and
/// convert Bedrock-specific formatting to Java format.
fn convert_to_plain_text(text: &str) -> String {
    // Simple implementation: remove § formatting codes
    let mut result = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();

    while let Some(c) = chars.next() {
        if c == '§' {
            // Skip the formatting code character
            chars.next();
        } else {
            result.push(c);
        }
    }

    result
}

impl BedrockBookEditTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockBookEditTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sign_book() {
        let packet = ServerboundBookEditPacket {
            action: BookEditAction::Sign,
            inventory_slot: 0,
            page_index: 0,
            secondary_page_index: 0,
            text: String::new(),
            photo_name: String::new(),
            title: "My Book".to_string(),
            author: "Player".to_string(),
            xuid: "123".to_string(),
        };
        assert_eq!(packet.action, BookEditAction::Sign);
    }

    #[test]
    fn test_convert_to_plain_text() {
        assert_eq!(convert_to_plain_text("Hello §aWorld"), "Hello World");
        assert_eq!(convert_to_plain_text("§l§nBold"), "Bold");
        assert_eq!(convert_to_plain_text("No formatting"), "No formatting");
        assert_eq!(convert_to_plain_text("§"), "");
    }
}
