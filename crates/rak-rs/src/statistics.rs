//! What a connection sent and received so far, with everything RakNet adds to the messages.
//!
//! No Java counterpart: Cloudburst's `RakMetrics` leaves the counting to whoever implements it.

use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};

/// How a connection is doing. The bytes are those of the UDP payloads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Statistics {
    pub datagrams_sent: u64,
    pub bytes_sent: u64,
    pub datagrams_received: u64,
    pub bytes_received: u64,
    /// Datagrams that were sent again, as the peer missed them or didn't confirm them in time.
    pub resent: u64,
    /// Datagrams of the peer that never arrived, or not yet.
    pub missing: u64,
}

/// What the task of a connection measures. Nobody else writes, so counting is a plain addition.
#[derive(Default)]
pub(crate) struct Measured {
    ping: AtomicI64,
    datagrams_sent: AtomicU64,
    bytes_sent: AtomicU64,
    datagrams_received: AtomicU64,
    bytes_received: AtomicU64,
    resent: AtomicU64,
    missing: AtomicU64,
}

fn add(counter: &AtomicU64, more: u64) {
    counter.store(counter.load(Ordering::Relaxed) + more, Ordering::Relaxed);
}

impl Measured {
    pub fn sent(&self, bytes: usize) {
        add(&self.datagrams_sent, 1);
        add(&self.bytes_sent, bytes as u64);
    }

    pub fn received(&self, bytes: usize) {
        add(&self.datagrams_received, 1);
        add(&self.bytes_received, bytes as u64);
    }

    pub fn set_losses(&self, resent: u64, missing: u64) {
        self.resent.store(resent, Ordering::Relaxed);
        self.missing.store(missing, Ordering::Relaxed);
    }

    pub fn set_ping(&self, milliseconds: i64) {
        self.ping.store(milliseconds, Ordering::Relaxed);
    }

    pub fn ping(&self) -> i64 {
        self.ping.load(Ordering::Relaxed)
    }

    pub fn read(&self) -> Statistics {
        let read = |counter: &AtomicU64| counter.load(Ordering::Relaxed);
        Statistics {
            datagrams_sent: read(&self.datagrams_sent),
            bytes_sent: read(&self.bytes_sent),
            datagrams_received: read(&self.datagrams_received),
            bytes_received: read(&self.bytes_received),
            resent: read(&self.resent),
            missing: read(&self.missing),
        }
    }
}
