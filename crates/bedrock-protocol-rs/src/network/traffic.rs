//! Counts what goes over a connection, for whoever wants to know it
//!
//! No Java counterpart: Java counts nothing of its connections.

use std::sync::atomic::{AtomicU64, Ordering};

/// One direction of a connection so far. The counters belong to the connection, so nobody waits for anybody.
#[derive(Debug, Default)]
pub struct Flow {
    bytes: AtomicU64,
    uncompressed: AtomicU64,
    packets: AtomicU64,
}

/// What a [`Flow`] was at one moment
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Moved {
    /// As the other side got or sent them: compressed and with their framing
    pub bytes: u64,
    /// The packets with their lengths, before compression
    pub uncompressed: u64,
    pub packets: u64,
}

impl Flow {
    /// So many more bytes, which are `packets` packets with `uncompressed` bytes
    pub fn add(&self, bytes: usize, uncompressed: usize, packets: usize) {
        for (counter, more) in [(&self.bytes, bytes), (&self.uncompressed, uncompressed), (&self.packets, packets)] {
            counter.fetch_add(more as u64, Ordering::Relaxed);
        }
    }

    pub fn read(&self) -> Moved {
        let read = |counter: &AtomicU64| counter.load(Ordering::Relaxed);
        Moved { bytes: read(&self.bytes), uncompressed: read(&self.uncompressed), packets: read(&self.packets) }
    }
}

/// Both directions of a connection, seen from here
#[derive(Debug, Default)]
pub struct Traffic {
    pub received: Flow,
    pub sent: Flow,
}
