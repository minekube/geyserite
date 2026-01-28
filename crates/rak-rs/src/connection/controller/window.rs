use std::collections::HashMap;

use crate::server::current_epoch;

#[derive(Debug, Clone)]
pub struct ReliableWindow {
    // The current window start and end
    window: (u32, u32),
    // The current window size
    size: u32,
    // the current queue of packets by timestamp
    queue: HashMap<u32, u64>,
}

impl ReliableWindow {
    pub fn new() -> Self {
        Self {
            window: (0, 8192),
            size: 8192,
            queue: HashMap::new(),
        }
    }

    pub fn insert(&mut self, index: u32) -> bool {
        // We already got this packet
        if self.queue.contains_key(&index) {
            return false;
        }

        // If index is below the window, it's already been processed
        if index < self.window.0 {
            return false;
        }

        // If index is beyond the window, force-advance past lost packets
        // to make room. This prevents a single lost packet from permanently
        // blocking the entire window.
        if index >= self.window.1 {
            let new_start = index.saturating_sub(self.size - 1);
            if new_start > self.window.0 {
                // Remove entries that fall outside the new window
                self.queue.retain(|k, _| *k >= new_start);
                self.window.0 = new_start;
                self.window.1 = new_start.wrapping_add(self.size);
            }
        }

        self.queue.insert(index, current_epoch());

        // Advance window past consecutive received packets from window.0
        if index == self.window.0 {
            self.adjust();
        }

        return true;
    }

    /// Attempts to adjust the window size, removing all out of date packets
    /// from the queue.
    pub fn adjust(&mut self) {
        // remove all packets that are out of date, that we got before the window,
        // increasing the window start and end if we can.
        while self.queue.contains_key(&self.window.0) {
            self.queue.remove(&self.window.0);
            self.window.0 = self.window.0.wrapping_add(1);
            self.window.1 = self.window.1.wrapping_add(1);
        }

        // if the window is too small or too big, make sure it's the right size.
        // corresponding to self.size
        let curr_size = self.window.1.wrapping_sub(self.window.0);
        if curr_size < self.size {
            self.window.1 = self.window.0.wrapping_add(self.size);
        } else if curr_size > self.size {
            self.window.0 = self.window.1.wrapping_sub(self.size);
        }
    }

    /// Returns all the packets that are in the window.
    pub fn missing(&self) -> Vec<u32> {
        let mut missing = Vec::new();

        for i in self.window.0..self.window.1 {
            if !self.queue.contains_key(&i) {
                missing.push(i);
            }
        }

        missing
    }

    pub fn range(&self) -> (u32, u32) {
        self.window
    }

    /// Set the window start to a specific sequence number.
    /// This is used after handshake to avoid reprocessing old packets.
    pub fn set_start(&mut self, start: u32) {
        self.window.0 = start;
        self.window.1 = start.wrapping_add(self.size);
        // Clear any entries that are now outside the window
        self.queue.retain(|k, _| *k >= self.window.0 && *k <= self.window.1);
    }

    /// Forcefully clears packets that are not in the window.
    /// This is used when the window is too small to fit all the packets.
    pub fn clear_outdated(&mut self) {
        //todo actually clear packets that are out of date!
        self.queue
            .retain(|k, _| *k >= self.window.0 && *k <= self.window.1);
    }
}

pub struct Window {
    // last round trip time
    pub rtt: u32,
}
