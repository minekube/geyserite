//! Bedrock book edit translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockBookEditTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockBookEditTranslator.java
//!
//! Handles book editing from Bedrock clients.
//! Uses a BookEditCache to rate-limit updates and avoid server kicks.

use crate::session::cache::{BookEditAction, PendingBookEdit};
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Bedrock book edit action (from the packet)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerboundBookEditAction {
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
    pub action: ServerboundBookEditAction,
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

        // Convert Bedrock formatting to plain text (strip formatting codes)
        let plain_text = convert_incoming_to_plain_text(&packet.text);

        // Convert to cache action type
        let cache_action = match packet.action {
            ServerboundBookEditAction::ReplacePage => BookEditAction::ReplacePage,
            ServerboundBookEditAction::AddPage => BookEditAction::AddPage,
            ServerboundBookEditAction::DeletePage => BookEditAction::DeletePage,
            ServerboundBookEditAction::SwapPages => BookEditAction::SwapPages,
            ServerboundBookEditAction::Sign => BookEditAction::Sign,
        };

        // Apply the edit to the cache and get the updated page list
        let pages = session.book_edit_cache().write().apply_edit(
            held_slot,
            cache_action,
            page,
            packet.secondary_page_index as usize,
            plain_text.clone(),
        );

        match packet.action {
            ServerboundBookEditAction::ReplacePage
            | ServerboundBookEditAction::AddPage
            | ServerboundBookEditAction::DeletePage
            | ServerboundBookEditAction::SwapPages => {
                // Queue the update in the cache (rate-limited)
                let pending = PendingBookEdit {
                    slot: held_slot,
                    pages,
                    title: None,
                };
                session.book_edit_cache().write().set_packet(pending);

                tracing::debug!(
                    "Book edit queued: {:?} page {} ({} chars)",
                    packet.action,
                    page,
                    packet.text.len()
                );
            }
            ServerboundBookEditAction::Sign => {
                // Validate title length
                let title = convert_incoming_to_plain_text(&packet.title);
                if title.len() > MAXIMUM_TITLE_LENGTH {
                    tracing::warn!(
                        "Book title length {} exceeds maximum {}",
                        title.len(),
                        MAXIMUM_TITLE_LENGTH
                    );
                    return;
                }

                // When signing, send the full page list with title
                let pending = PendingBookEdit {
                    slot: held_slot,
                    pages,
                    title: Some(title.clone()),
                };
                session.book_edit_cache().write().set_packet(pending);

                // Force send immediately since there won't be more edits after signing
                session.check_book_edit_for_send();

                // Clear the book state since it's been signed
                session.book_edit_cache().write().clear_book();

                log_book_signed(title.len(), packet.author.len());
            }
        }
    }
}

/// Book metadata is client-controlled; diagnostic output intentionally carries lengths only.
pub(crate) fn log_book_signed(title_len: usize, author_len: usize) {
    tracing::debug!("Book signed (title_len={title_len}, author_len={author_len})");
}

/// Convert Bedrock formatting codes in incoming book text to plain text.
///
/// Strips § formatting codes from text. Java Edition doesn't support
/// formatting codes in book text, so they need to be removed - unless the
/// `gameplay.block-legacy-codes` config option is disabled, in which case the
/// text is passed through unchanged (matches
/// `MessageTranslator.convertIncomingToPlainText` from GeyserMC/Geyser@850d4deed).
fn convert_incoming_to_plain_text(text: &str) -> String {
    let block_legacy_codes = crate::geyser::Geyser::try_instance()
        .map(|geyser| geyser.config().gameplay.block_legacy_codes)
        .unwrap_or(true);

    if !block_legacy_codes {
        return text.to_string();
    }

    // Remove § formatting codes (each § followed by a color/format character)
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
            action: ServerboundBookEditAction::Sign,
            inventory_slot: 0,
            page_index: 0,
            secondary_page_index: 0,
            text: String::new(),
            photo_name: String::new(),
            title: "My Book".to_string(),
            author: "Player".to_string(),
            xuid: "123".to_string(),
        };
        assert_eq!(packet.action, ServerboundBookEditAction::Sign);
    }

    #[test]
    fn test_convert_incoming_to_plain_text() {
        assert_eq!(convert_incoming_to_plain_text("Hello §aWorld"), "Hello World");
        assert_eq!(convert_incoming_to_plain_text("§l§nBold"), "Bold");
        assert_eq!(convert_incoming_to_plain_text("No formatting"), "No formatting");
        assert_eq!(convert_incoming_to_plain_text("§"), "");
    }
}
