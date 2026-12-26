//! What waits for a part or a message that is still missing, of all connections together
//!
//! No Java counterpart: there every connection has limits, but nothing limits all of them. The parts are
//! acknowledged already, so the peer never sends them again, and dropping one would lose its message and everything
//! after it. So if there is too much, a connection has to end, and it must not be that of an honest player:
//!
//! - Above the limit it is the one with the most, but never one with at most [`ALWAYS_ALLOWED`]. A login has less,
//!   and somebody with many small connections must not be able to end the larger ones of others.
//! - Those can still be many. So above [`END`] times the limit it is the one that has been waiting for the longest,
//!   however little it has. A login is complete after seconds, but who wants to fill the memory has to keep theirs.
//!   So all of them together never have more than that, besides what arrives until the next tick. Only somebody who
//!   sends all of it again while a player logs in, from many addresses, could still end that login.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};

/// What a connection may have even if there is too much
const ALWAYS_ALLOWED: usize = 512 * 1024;

/// How many times the limit there can be at most
const END: usize = 3;

/// The connections, and how many bytes all of them may have
pub(crate) struct Unfinished {
    max_bytes: AtomicUsize,
    bytes: AtomicUsize,
    /// Who has been waiting for the longest is the first
    connections: Mutex<Vec<Weak<AtomicUsize>>>,
}

pub(crate) static ALL: Unfinished = Unfinished::new(usize::MAX);

/// Sets how many bytes of messages that are not complete, or not in order yet, all connections together may have before
/// one with many of them has to end. At three times as many it is the oldest. There is no limit by default, besides
/// those of each connection.
pub fn set_max_unfinished_bytes(bytes: usize) {
    ALL.max_bytes.store(bytes, Ordering::Relaxed);
}

/// How many bytes of messages that are not complete, or not in order yet, all connections together have
pub fn unfinished_bytes() -> usize {
    ALL.bytes.load(Ordering::Relaxed)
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
    /// and it is the one to blame.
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
        let (all, max) = (self.all.bytes.load(Ordering::Relaxed), self.all.max_bytes.load(Ordering::Relaxed));
        let too_much = all.saturating_sub(max.saturating_mul(END));
        if all <= max || (bytes <= ALWAYS_ALLOWED && too_much == 0) {
            return false;
        }
        let connections = self.all.connections.lock().unwrap_or_else(PoisonError::into_inner);
        let bytes_of = |other: &Weak<AtomicUsize>| other.upgrade().map_or(0, |other| other.load(Ordering::Relaxed));
        if bytes > ALWAYS_ALLOWED && connections.iter().all(|other| bytes_of(other) <= bytes) {
            return true;
        }
        // As many of the oldest as it takes, each in its own tick. One after the other would take too long. This only
        // looks at these, as there can be thousands of connections.
        let mut older = 0;
        for other in connections.iter() {
            if older >= too_much {
                return false;
            }
            if std::ptr::eq(other.as_ptr(), Arc::as_ptr(own)) {
                return true;
            }
            older += bytes_of(other);
        }
        false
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

    const MIB: usize = 1024 * 1024;

    #[test]
    fn only_the_connection_with_the_most_has_to_end() {
        static ALL: Unfinished = Unfinished::new(8 * MIB);
        let [mut a, mut b, mut c] = std::array::from_fn(|_| ALL.share());
        assert!(!a.update(5 * MIB));
        assert!(!b.update(3 * MIB));
        // Whoever brings it over the limit isn't to blame if somebody else has more
        assert!(!c.update(MIB));
        assert!(a.update(5 * MIB));
        drop(a);
        assert!(!b.update(3 * MIB) && !c.update(5 * MIB));
        assert!(c.update(5 * MIB + 1));
        // A single one may have all of it
        assert!(!b.update(0) && !c.update(8 * MIB));
        drop((b, c));
        assert_eq!(ALL.bytes.load(Ordering::Relaxed), 0);
        assert!(ALL.connections.lock().unwrap().is_empty());
    }

    /// Everybody gets a part of their login in each round, until it is complete. Returns how many had to leave, and the
    /// most that all connections had, also those of others.
    fn logins(all: &'static Unfinished, sizes: &[usize], mut others: impl FnMut()) -> (usize, usize) {
        const PART: usize = 1400;
        let mut players: Vec<_> = sizes.iter().map(|size| (all.share(), 0, *size)).collect();
        let (mut ended, mut most) = (0, 0);
        while !players.is_empty() {
            others();
            players.retain_mut(|(share, bytes, size)| {
                *bytes += PART;
                if *bytes >= *size {
                    share.update(0);
                    return false;
                }
                let ends = share.update(*bytes);
                ended += usize::from(ends);
                !ends
            });
            most = most.max(all.bytes.load(Ordering::Relaxed));
        }
        (ended, most)
    }

    #[test]
    fn a_hundred_honest_players_log_in_at_once() {
        static ALL: Unfinished = Unfinished::new(8 * MIB);
        // Together more than twice the limit
        let (ended, most) = logins(&ALL, &[200_000; 100], || {});
        assert_eq!(ended, 0);
        assert!((2 * 8 * MIB..END * 8 * MIB).contains(&most), "{most}");
        // Large skins
        assert_eq!(logins(&ALL, &[500_000; 40], || {}).0, 0);
    }

    #[test]
    fn many_small_connections_end_no_honest_login() {
        static ALL: Unfinished = Unfinished::new(8 * MIB);
        for (connections, bytes) in [(90, 91_000), (18, 460_000), (60, 460_000), (400, 91_000), (5000, 9000)] {
            // An address has 10 connections at most and can connect 3 times in 4 seconds, in which the logins are done
            let comes_back = |index: usize| index % 10 < 3;
            let mut attackers: Vec<_> = (0..connections).map(|index| (ALL.share(), bytes, comes_back(index))).collect();
            let hold = || {
                attackers.retain_mut(|(share, has, comes_back)| {
                    // Three times as fast as the players
                    *has = (*has + 4200).min(bytes);
                    if !share.update(*has) {
                        return true;
                    }
                    (*share, *has) = (ALL.share(), 0);
                    std::mem::take(comes_back)
                });
            };
            let (ended, most) = logins(&ALL, &[200_000; 10], hold);
            assert_eq!(ended, 0, "{connections} connections with {bytes} bytes");
            // One round of parts can be above the end, as nobody looks before it arrived
            assert!(most <= END * 8 * MIB + connections * bytes / 2, "{most}");
            drop(attackers);
            assert_eq!(ALL.bytes.load(Ordering::Relaxed), 0);
        }
    }

    #[test]
    fn there_is_an_end_however_many_there_are() {
        static ALL: Unfinished = Unfinished::new(8 * MIB);
        let mut attackers: Vec<_> = (0..1000).map(|_| Some(ALL.share())).collect();
        let mut most = 0;
        for bytes in (0..=ALWAYS_ALLOWED).step_by(8 * 1024).skip(1) {
            for share in &mut attackers {
                if share.as_mut().is_some_and(|share| share.update(bytes)) {
                    *share = None;
                }
                most = most.max(ALL.bytes.load(Ordering::Relaxed));
            }
        }
        let left = attackers.iter().flatten().count();
        assert!(ALL.bytes.load(Ordering::Relaxed) <= END * 8 * MIB, "{left} are left");
        println!("at most {most} bytes, {left} of 1000 are left");
        // What arrives until the oldest had their turn
        assert!(most <= END * 8 * MIB + 1000 * 8 * 1024, "{most}");
    }
}
