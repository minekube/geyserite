//! What waits for a part or a message that is still missing, of all connections together
//!
//! No Java counterpart: there every connection has limits, but nothing limits all of them. The parts are
//! acknowledged already, so the peer never sends them again, and dropping one would lose its message and everything
//! after it. So if there is too much, the connection with the most has to end.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};

/// The connections, and how many bytes all of them may have
pub(crate) struct Unfinished {
    max_bytes: AtomicUsize,
    bytes: AtomicUsize,
    connections: Mutex<Vec<Weak<AtomicUsize>>>,
}

pub(crate) static ALL: Unfinished = Unfinished::new(usize::MAX);

/// Sets how many bytes of messages that are not complete, or not in order yet, all connections together may have. There
/// is no limit by default, besides those of each connection.
pub fn set_max_unfinished_bytes(bytes: usize) {
    ALL.max_bytes.store(bytes, Ordering::Relaxed);
}

/// The part of one connection. Nothing is left of it when it is dropped.
pub(crate) struct Share {
    all: &'static Unfinished,
    /// Missing while there is nothing, as with almost every connection
    own: Option<Arc<AtomicUsize>>,
}

impl Unfinished {
    pub const fn new(max_bytes: usize) -> Self {
        Self {
            max_bytes: AtomicUsize::new(max_bytes),
            bytes: AtomicUsize::new(0),
            connections: Mutex::new(Vec::new()),
        }
    }

    pub fn share(&'static self) -> Share {
        Share { all: self, own: None }
    }
}

impl Share {
    /// Tells how many bytes the connection has now. Returns whether it has to end, as all of them together have too much
    /// and nobody has more.
    pub fn update(&mut self, bytes: usize) -> bool {
        if bytes == 0 && self.own.is_none() {
            return false;
        }
        let own = self.own.get_or_insert_with(|| {
            let own = Arc::default();
            let mut connections = self.all.connections.lock().unwrap_or_else(PoisonError::into_inner);
            connections.push(Arc::downgrade(&own));
            own
        });
        // Added before it is taken away, so the sum is never below zero
        self.all.bytes.fetch_add(bytes, Ordering::Relaxed);
        self.all.bytes.fetch_sub(own.swap(bytes, Ordering::Relaxed), Ordering::Relaxed);
        if bytes == 0 {
            self.leave();
            return false;
        }
        if self.all.bytes.load(Ordering::Relaxed) <= self.all.max_bytes.load(Ordering::Relaxed) {
            return false;
        }
        let connections = self.all.connections.lock().unwrap_or_else(PoisonError::into_inner);
        connections.iter().filter_map(Weak::upgrade).all(|other| other.load(Ordering::Relaxed) <= bytes)
    }

    fn leave(&mut self) {
        let Some(own) = self.own.take() else { return };
        self.all.bytes.fetch_sub(own.swap(0, Ordering::Relaxed), Ordering::Relaxed);
        let mut connections = self.all.connections.lock().unwrap_or_else(PoisonError::into_inner);
        connections.retain(|other| !std::ptr::eq(other.as_ptr(), Arc::as_ptr(&own)));
    }
}

impl Drop for Share {
    fn drop(&mut self) {
        self.leave();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_connection_with_the_most_has_to_end() {
        static ALL: Unfinished = Unfinished::new(1000);
        let [mut a, mut b, mut c] = std::array::from_fn(|_| ALL.share());
        assert!(!a.update(600));
        assert!(!b.update(300));
        assert!(!c.update(100));
        // Whoever brings it over the limit isn't to blame if somebody else has more
        assert!(!c.update(200));
        assert!(a.update(600));
        drop(a);
        assert!(!b.update(300) && !c.update(700));
        assert!(c.update(701));
        // A single one may have all of it
        assert!(!b.update(0) && !c.update(1000));
        drop((b, c));
        assert_eq!(ALL.bytes.load(Ordering::Relaxed), 0);
        assert!(ALL.connections.lock().unwrap().is_empty());
    }
}
