//! Book edit cache for rate-limiting book updates
//!
//! Ported from: org/geysermc/geyser/session/cache/BookEditCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/BookEditCache.java
//!
//! Manages updating the current writable book.
//! Java sends book updates less frequently than Bedrock, and this can cause issues
//! with servers that rate limit book packets. Because of this, we need to ensure
//! packets are only sent every second or so at maximum.

use std::time::Instant;

/// Pending book edit packet data
#[derive(Debug, Clone)]
pub struct PendingBookEdit {
    /// Hotbar slot containing the book (0-8)
    pub slot: i32,
    /// Book pages content
    pub pages: Vec<String>,
    /// Book title (Some = signing, None = editing)
    pub title: Option<String>,
}

/// Cache for book edit rate limiting
///
/// Used to batch book edit packets to avoid rate limiting on Java servers.
/// Also maintains the running page list for the currently edited book.
#[derive(Debug, Default)]
pub struct BookEditCache {
    /// The pending book edit packet to send
    packet: Option<PendingBookEdit>,
    /// Timestamp of the last book update sent to the server
    last_book_update: Option<Instant>,
    /// The current page list for the book being edited
    /// This is maintained across edits until the book is signed or the player
    /// switches to a different book. Updated by apply_edit().
    current_pages: Vec<String>,
    /// The slot of the book currently being edited
    current_book_slot: Option<i32>,
}

/// Book edit action type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookEditAction {
    ReplacePage,
    AddPage,
    DeletePage,
    SwapPages,
    Sign,
}

impl BookEditCache {
    /// Create a new book edit cache
    pub fn new() -> Self {
        Self::default()
    }

    /// Apply a book edit action and return the updated page list
    ///
    /// This maintains the running page list for proper delete/swap operations.
    /// The returned pages should be sent in the PendingBookEdit.
    pub fn apply_edit(
        &mut self,
        slot: i32,
        action: BookEditAction,
        page_index: usize,
        secondary_page_index: usize,
        text: String,
    ) -> Vec<String> {
        // If switching to a different book, reset the pages
        if self.current_book_slot != Some(slot) {
            self.current_pages.clear();
            self.current_book_slot = Some(slot);
        }

        match action {
            BookEditAction::ReplacePage => {
                // Expand pages list if necessary
                while self.current_pages.len() <= page_index {
                    self.current_pages.push(String::new());
                }
                self.current_pages[page_index] = text;
            }
            BookEditAction::AddPage => {
                // Expand pages list if necessary
                while self.current_pages.len() < page_index {
                    self.current_pages.push(String::new());
                }
                // Insert at the specified position
                if page_index <= self.current_pages.len() {
                    self.current_pages.insert(page_index, text);
                } else {
                    self.current_pages.push(text);
                }
            }
            BookEditAction::DeletePage => {
                if page_index < self.current_pages.len() {
                    self.current_pages.remove(page_index);
                }
            }
            BookEditAction::SwapPages => {
                if page_index < self.current_pages.len()
                    && secondary_page_index < self.current_pages.len()
                {
                    self.current_pages.swap(page_index, secondary_page_index);
                }
            }
            BookEditAction::Sign => {
                // Don't modify pages for signing - they stay as-is
            }
        }

        // Remove trailing empty pages (Java behavior)
        while !self.current_pages.is_empty()
            && self.current_pages.last().map_or(false, |p| p.is_empty())
        {
            self.current_pages.pop();
        }

        self.current_pages.clone()
    }

    /// Get the current page list
    pub fn current_pages(&self) -> &[String] {
        &self.current_pages
    }

    /// Clear the book edit state (e.g., when book is signed or player closes it)
    pub fn clear_book(&mut self) {
        self.current_pages.clear();
        self.current_book_slot = None;
    }

    /// Set the pending book edit packet
    pub fn set_packet(&mut self, packet: PendingBookEdit) {
        self.packet = Some(packet);
    }

    /// Clear the pending book edit packet
    pub fn clear_packet(&mut self) {
        self.packet = None;
    }

    /// Check if there is a pending packet
    pub fn has_pending_packet(&self) -> bool {
        self.packet.is_some()
    }

    /// Take the pending packet if enough time has passed since the last update
    ///
    /// Returns the packet if:
    /// - There is a pending packet
    /// - At least 1 second has passed since the last book update
    ///
    /// This is used to rate-limit book edit packets to avoid kicks on servers
    /// like Spigot that rate limit book packets.
    pub fn try_take_packet(&mut self) -> Option<PendingBookEdit> {
        // No pending packet
        if self.packet.is_none() {
            return None;
        }

        // Check if enough time has passed (1 second minimum between updates)
        if let Some(last_update) = self.last_book_update {
            if last_update.elapsed().as_millis() < 1000 {
                return None;
            }
        }

        // Take the packet and update the timestamp
        self.last_book_update = Some(Instant::now());
        self.packet.take()
    }

    /// Force take the packet regardless of timing
    ///
    /// Used when the player signs the book (no more updates coming).
    pub fn force_take_packet(&mut self) -> Option<PendingBookEdit> {
        self.last_book_update = Some(Instant::now());
        self.packet.take()
    }

    /// Get time since last book update in milliseconds
    pub fn time_since_last_update(&self) -> Option<u128> {
        self.last_book_update.map(|t| t.elapsed().as_millis())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_book_edit_cache_new() {
        let cache = BookEditCache::new();
        assert!(!cache.has_pending_packet());
        assert!(cache.time_since_last_update().is_none());
    }

    #[test]
    fn test_book_edit_cache_set_packet() {
        let mut cache = BookEditCache::new();
        let packet = PendingBookEdit {
            slot: 0,
            pages: vec!["Page 1".to_string(), "Page 2".to_string()],
            title: None,
        };
        cache.set_packet(packet);
        assert!(cache.has_pending_packet());
    }

    #[test]
    fn test_book_edit_cache_clear_packet() {
        let mut cache = BookEditCache::new();
        let packet = PendingBookEdit {
            slot: 0,
            pages: vec!["Page 1".to_string()],
            title: None,
        };
        cache.set_packet(packet);
        assert!(cache.has_pending_packet());

        cache.clear_packet();
        assert!(!cache.has_pending_packet());
    }

    #[test]
    fn test_book_edit_cache_force_take() {
        let mut cache = BookEditCache::new();
        let packet = PendingBookEdit {
            slot: 0,
            pages: vec!["Page 1".to_string()],
            title: Some("My Book".to_string()),
        };
        cache.set_packet(packet);

        let taken = cache.force_take_packet();
        assert!(taken.is_some());
        assert!(!cache.has_pending_packet());

        let packet = taken.unwrap();
        assert_eq!(packet.slot, 0);
        assert_eq!(packet.pages.len(), 1);
        assert_eq!(packet.title, Some("My Book".to_string()));
    }

    #[test]
    fn test_book_edit_cache_rate_limiting() {
        let mut cache = BookEditCache::new();
        let packet = PendingBookEdit {
            slot: 0,
            pages: vec!["Page 1".to_string()],
            title: None,
        };
        cache.set_packet(packet.clone());

        // First take should succeed (no previous update)
        let taken = cache.try_take_packet();
        assert!(taken.is_some());

        // Set another packet immediately
        cache.set_packet(packet.clone());

        // Second take should fail (rate limited - less than 1 second passed)
        let taken = cache.try_take_packet();
        assert!(taken.is_none());

        // Packet should still be pending
        assert!(cache.has_pending_packet());
    }
}
