//! One budget for everything that waits for all players
//!
//! No Java counterpart: there it all is in one heap that an administrator makes large enough. Here every place in which
//! something waits has a limit for each player, but together these are far more than a small container has.
//!
//! There are two kinds of places:
//!
//! - What waits for the processor: packets of the servers until they are translated, and those for the clients until they
//!   are compressed. That gets free by itself in a moment. If there is too much, whoever has more than their share
//!   reads nothing more from their server meanwhile.
//! - What waits for a client or a server that is slow. That can take as long as it wants, so it only holds back the
//!   player whose it is, and nobody else ever waits for it. It leaves less for the first kind, but at least half.
//!
//! A share is a level: if nobody had more than that, everything would fit. So the players with the most wait first, and
//! who has little never does. Whoever asks has queued their packet already, so one always passes, however large, and
//! nobody waits forever. Nobody has to leave because of the budget.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Weak};
use std::time::Instant;

use bedrock_protocol_rs::network::unfinished_bytes;
use parking_lot::Mutex;

/// The part of the memory limit that may wait
const PART: u64 = 8;

/// Without a limit only the first kind counts, as the processor doesn't get faster by more that waits for it
const WITHOUT_LIMIT: usize = 8 * 1024 * 1024;

/// With a limit in which hardly anybody can play
const LEAST: usize = 2 * 1024 * 1024;

/// While little memory is left only this part of the budget is for the processor. It has enough to do with that, more
/// would only wait for it. That matters after the process could not run for a while: the servers have sent all that time,
/// and everything comes at once.
const PART_WHILE_SHORT: usize = 4;

/// What may wait for the processor then for each player however much waits for the others. A packet that is larger still
/// passes, as nobody has to wait before there is one.
const LEAST_WHILE_SHORT: usize = 8 * 1024;

/// How long a level stays as it is, in microseconds. A chunk is compressed in a few milliseconds.
const LEVEL_AGE: u64 = 2000;

/// Where something of a player waits
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    /// Packets that were read, until they are translated
    Reading,
    /// Packets for the client that are not compressed yet
    Uncompressed,
    /// Compressed batches for the client in memory, without what is in a file
    Stored,
    /// What the client did not acknowledge yet
    Transport,
    /// What the client sent, until the Java server has it
    ToServer,
}

const PLACES: usize = 5;

impl Place {
    fn is_for_processor(self) -> bool {
        matches!(self, Self::Reading | Self::Uncompressed)
    }
}

/// What all players have together
pub(crate) struct Budget {
    bytes: usize,
    /// Whether slow clients and servers count, which they only do with a memory limit
    counts_slow: bool,
    for_processor: AtomicUsize,
    for_others: AtomicUsize,
    /// What the transports have of messages that are not complete, which may belong to nobody yet
    unfinished: fn() -> usize,
    is_short: fn() -> bool,
    shares: Mutex<Vec<Weak<Own>>>,
    started: Instant,
    processor_level: Level,
    others_level: Level,
}

/// A level that was calculated a moment ago
#[derive(Default)]
struct Level {
    bytes: AtomicUsize,
    /// In microseconds after the start, 0 if it never was
    calculated: AtomicU64,
}

/// What one player has in each place
#[derive(Default)]
struct Own([AtomicUsize; PLACES]);

impl Own {
    fn sum(&self, for_processor: bool) -> usize {
        const ALL: [Place; PLACES] = [Place::Reading, Place::Uncompressed, Place::Stored, Place::Transport, Place::ToServer];
        let places = ALL.into_iter().filter(|place| place.is_for_processor() == for_processor);
        places.map(|place| self.0[place as usize].load(Ordering::Relaxed)).sum()
    }
}

/// The part of one player. When it is dropped, everything is given back.
pub(crate) struct Share {
    own: Arc<Own>,
    budget: &'static Budget,
}

static ALL: LazyLock<Budget> =
    LazyLock::new(|| Budget {
        unfinished: unfinished_bytes,
        is_short: crate::memory::is_short,
        ..Budget::new(crate::memory::limit())
    });

impl Budget {
    pub fn new(memory_limit: Option<u64>) -> Self {
        let bytes = memory_limit
            .map_or(WITHOUT_LIMIT, |limit| usize::try_from(limit / PART).unwrap_or(usize::MAX).max(LEAST));
        Self {
            bytes,
            counts_slow: memory_limit.is_some(),
            for_processor: AtomicUsize::new(0),
            for_others: AtomicUsize::new(0),
            unfinished: || 0,
            is_short: || false,
            shares: Mutex::default(),
            started: Instant::now(),
            processor_level: Level::default(),
            others_level: Level::default(),
        }
    }

    pub fn share(&'static self) -> Share {
        let own = Arc::<Own>::default();
        self.shares.lock().push(Arc::downgrade(&own));
        Share { own, budget: self }
    }

    fn sum(&self, for_processor: bool) -> &AtomicUsize {
        if for_processor { &self.for_processor } else { &self.for_others }
    }

    /// How much of one kind there may be. The processor always gets half of the budget, and what it doesn't use of that
    /// is for the others.
    fn room(&self, for_processor: bool) -> usize {
        if !self.counts_slow {
            return if for_processor { self.bytes } else { usize::MAX };
        }
        if for_processor {
            if (self.is_short)() {
                return self.bytes / PART_WHILE_SHORT;
            }
            let slow = self.for_others.load(Ordering::Relaxed).saturating_add((self.unfinished)());
            self.bytes.saturating_sub(slow.min(self.bytes / 2))
        } else {
            // Who doesn't complete their messages must not slow down the servers of others. For the processor there is
            // always enough so that it has something to do.
            self.bytes.saturating_sub(self.for_processor())
        }
    }

    pub fn for_processor(&self) -> usize {
        self.for_processor.load(Ordering::Relaxed)
    }

    fn is_full(&self, for_processor: bool) -> bool {
        self.sum(for_processor).load(Ordering::Relaxed) > self.room(for_processor)
    }

    /// How much each player may have of one kind
    fn level(&self, for_processor: bool) -> usize {
        let level = if for_processor { &self.processor_level } else { &self.others_level };
        let now = self.started.elapsed().as_micros() as u64 + 1;
        let calculated = level.calculated.load(Ordering::Relaxed);
        if calculated == 0 || now.saturating_sub(calculated) >= LEVEL_AGE {
            // Whoever comes at the same time takes the one from before
            if let Some(shares) = self.shares.try_lock() {
                let all = shares.iter().filter_map(Weak::upgrade).map(|own| own.sum(for_processor)).collect();
                level.bytes.store(level_of(all, self.room(for_processor)), Ordering::Relaxed);
                level.calculated.store(now, Ordering::Relaxed);
            }
        }
        level.bytes.load(Ordering::Relaxed)
    }
}

/// How much each may have so that all of them together have no more than there is room for
fn level_of(mut waiting: Vec<usize>, room: usize) -> usize {
    waiting.sort_unstable();
    let mut left = room;
    for (index, bytes) in waiting.iter().enumerate() {
        let share = left / (waiting.len() - index);
        if *bytes > share {
            return share;
        }
        left -= bytes;
    }
    usize::MAX
}

impl Share {
    /// The part of a new player
    pub fn of_all() -> Self {
        ALL.share()
    }

    /// Tells how many bytes a place has now
    pub fn set(&self, place: Place, bytes: usize) {
        let before = self.own.0[place as usize].swap(bytes, Ordering::Relaxed);
        // Wraps around if it is less now
        self.budget.sum(place.is_for_processor()).fetch_add(bytes.wrapping_sub(before), Ordering::Relaxed);
    }

    /// Something more is in a place. It has to be taken away again with [`Self::remove`].
    pub fn add(&self, place: Place, bytes: usize) {
        self.own.0[place as usize].fetch_add(bytes, Ordering::Relaxed);
        self.budget.sum(place.is_for_processor()).fetch_add(bytes, Ordering::Relaxed);
    }

    pub fn remove(&self, place: Place, bytes: usize) {
        self.own.0[place as usize].fetch_sub(bytes, Ordering::Relaxed);
        self.budget.sum(place.is_for_processor()).fetch_sub(bytes, Ordering::Relaxed);
    }

    /// How many bytes a place has
    pub fn bytes(&self, place: Place) -> usize {
        self.own.0[place as usize].load(Ordering::Relaxed)
    }

    /// Whether as much waits for the processor as may
    pub fn is_full(&self) -> bool {
        self.budget.is_full(true)
    }

    /// Whether as much waits for the processor as may, and this player has more of it than their share, which is at
    /// least so many bytes. It gets less without anything that the player or anybody else does.
    pub fn has_too_much(&self, least: usize) -> bool {
        let own = self.own.sum(true);
        let least = if (self.budget.is_short)() { least.min(LEAST_WHILE_SHORT) } else { least };
        own > least && self.is_full() && own > self.budget.level(true)
    }

    /// How much may wait for the client and the server of this player before their server has to wait, which is
    /// `usually` as long as there is room for everybody, and never less than `least`
    pub fn may_wait(&self, usually: usize, least: usize) -> usize {
        if self.budget.is_full(false) { usually.min(self.budget.level(false).max(least)) } else { usually }
    }
}

impl Drop for Share {
    fn drop(&mut self) {
        for (place, bytes) in self.own.0.iter().enumerate() {
            let is_for_processor = place <= Place::Uncompressed as usize;
            self.budget.sum(is_for_processor).fetch_sub(bytes.swap(0, Ordering::Relaxed), Ordering::Relaxed);
        }
        let mut shares = self.budget.shares.lock();
        shares.retain(|other| !std::ptr::eq(other.as_ptr(), Arc::as_ptr(&self.own)));
        if shares.capacity() > 64 && shares.capacity() / 4 > shares.len() {
            shares.shrink_to_fit();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KIB: usize = 1024;
    const MIB: usize = 1024 * KIB;

    fn budget(memory_limit: Option<u64>) -> &'static Budget {
        Box::leak(Box::new(Budget::new(memory_limit)))
    }

    /// The level is only calculated now and then
    fn a_moment() {
        std::thread::sleep(std::time::Duration::from_micros(LEVEL_AGE + 500));
    }

    #[test]
    fn it_is_an_eighth_of_the_limit() {
        assert_eq!([None, Some(8 << 20), Some(32 << 20), Some(1 << 30)].map(|it| budget(it).bytes / MIB), [8, 2, 4, 128]);
    }

    #[test]
    fn a_level_lets_everything_fit() {
        let total = |waiting: &[usize], level: usize| waiting.iter().map(|bytes| *bytes.min(&level)).sum::<usize>();
        assert_eq!(level_of(vec![], 0), usize::MAX);
        assert_eq!(level_of(vec![7 * MIB, MIB], 8 * MIB), usize::MAX);
        // Only the one with the most
        let waiting = [16 * MIB, 2 * MIB, MIB, 0];
        assert_eq!(level_of(waiting.to_vec(), 8 * MIB), 5 * MIB);
        assert_eq!(total(&waiting, 5 * MIB), 8 * MIB);
        let mut waiting = vec![4 * MIB; 62];
        waiting.extend([10 * KIB; 38]);
        let level = level_of(waiting.clone(), 8 * MIB);
        assert!(level > 10 * KIB && total(&waiting, level) <= 8 * MIB, "{level}");
    }

    #[test]
    fn who_has_more_than_their_share_waits_for_the_processor() {
        let budget = budget(Some(64 << 20));
        let [many, some, few] = std::array::from_fn(|_| budget.share());
        many.set(Place::Uncompressed, 5 * MIB);
        some.add(Place::Reading, MIB);
        some.set(Place::Uncompressed, MIB);
        few.set(Place::Uncompressed, 100 * KIB);
        assert!([&many, &some, &few].iter().all(|share| !share.is_full() && !share.has_too_much(0)));
        many.set(Place::Uncompressed, 7 * MIB);
        assert!(few.is_full());
        assert_eq!([&many, &some, &few].map(|share| share.has_too_much(0)), [true, false, false]);
        // Both places count together for a player
        some.add(Place::Reading, 5 * MIB);
        a_moment();
        assert_eq!([&many, &some, &few].map(|share| share.has_too_much(0)), [true, true, false]);
        assert!(!many.has_too_much(7 * MIB));
        some.remove(Place::Reading, 6 * MIB);
        many.set(Place::Uncompressed, MIB);
        assert!(!many.is_full() && !many.has_too_much(0));
    }

    #[test]
    fn slow_clients_only_hold_back_themselves() {
        let budget = budget(Some(64 << 20));
        let [slow, also_slow, fast] = std::array::from_fn(|_| budget.share());
        slow.set(Place::Stored, 20 * MIB);
        slow.set(Place::Transport, 128 * KIB);
        also_slow.set(Place::Transport, 100 * KIB);
        // The processor still has its half
        fast.set(Place::Uncompressed, 3 * MIB);
        assert!(!fast.is_full() && !fast.has_too_much(0));
        assert!(!slow.has_too_much(0));
        assert_eq!(fast.may_wait(4 * MIB, 64 * KIB), 4 * MIB);
        a_moment();
        let level = slow.may_wait(16 * MIB, 64 * KIB);
        // 8 MiB without the 3 of the processor
        assert!(level > 4 * MIB && level < 5 * MIB, "{level}");
        assert_eq!(also_slow.may_wait(MIB, 64 * KIB), MIB);
        fast.set(Place::Uncompressed, 5 * MIB);
        assert!(fast.is_full() && fast.has_too_much(0));
    }

    #[test]
    fn logins_that_are_not_complete_only_leave_less_for_the_processor() {
        let budget: &Budget = Box::leak(Box::new(Budget { unfinished: || 20 * MIB, ..Budget::new(Some(64 << 20)) }));
        let share = budget.share();
        share.set(Place::Uncompressed, 4 * MIB);
        assert!(!share.is_full());
        share.set(Place::Transport, MIB);
        assert_eq!(share.may_wait(4 * MIB, 64 * KIB), 4 * MIB);
        share.set(Place::Uncompressed, 4 * MIB + 1);
        assert!(share.is_full());
    }

    #[test]
    fn less_waits_for_the_processor_while_the_memory_is_short() {
        use std::sync::atomic::AtomicBool;
        static IS_SHORT: AtomicBool = AtomicBool::new(false);
        let is_short = || IS_SHORT.load(Ordering::Relaxed);
        let budget: &Budget = Box::leak(Box::new(Budget { is_short, ..Budget::new(Some(64 << 20)) }));
        let shares: Vec<_> = (0..100).map(|_| budget.share()).collect();
        shares.iter().for_each(|share| share.set(Place::Uncompressed, 60 * KIB));
        assert!(!shares[0].has_too_much(64 * KIB));
        IS_SHORT.store(true, Ordering::Relaxed);
        a_moment();
        assert!(shares.iter().all(|share| share.has_too_much(64 * KIB)));
        // It is over once so much is done, and whoever has little never waits
        shares[1..].iter().for_each(|share| share.set(Place::Uncompressed, 20 * KIB));
        shares[0].set(Place::Uncompressed, 8 * KIB);
        a_moment();
        assert!(!shares[0].has_too_much(64 * KIB) && !shares[1].has_too_much(64 * KIB));
        // Slow clients have as much as before
        shares[0].set(Place::Transport, MIB);
        assert_eq!(shares[0].may_wait(4 * MIB, 64 * KIB), 4 * MIB);
    }

    #[test]
    fn nobody_gets_less_than_they_need_to_get_on() {
        let budget = budget(Some(64 << 20));
        let shares: Vec<_> = (0..1000).map(|_| budget.share()).collect();
        shares.iter().for_each(|share| share.set(Place::Transport, 128 * KIB));
        assert_eq!(shares[0].may_wait(4 * MIB, 64 * KIB), 64 * KIB);
        shares.iter().for_each(|share| share.set(Place::Uncompressed, 60 * KIB));
        assert!(shares[0].is_full() && !shares[0].has_too_much(64 * KIB));
    }

    #[test]
    fn without_a_limit_slow_clients_do_not_count() {
        let budget = budget(None);
        let share = budget.share();
        share.set(Place::Stored, 500 * MIB);
        assert_eq!(share.may_wait(4 * MIB, 0), 4 * MIB);
        share.set(Place::Uncompressed, 8 * MIB);
        assert!(!share.is_full());
        share.set(Place::Uncompressed, 8 * MIB + 1);
        assert!(share.has_too_much(64 * KIB));
    }

    #[test]
    fn everything_is_given_back() {
        let budget = budget(Some(64 << 20));
        std::thread::scope(|scope| {
            for thread in 0..8 {
                scope.spawn(move || {
                    for round in 0..500 {
                        let share = budget.share();
                        for place in [Place::Reading, Place::Uncompressed, Place::Stored, Place::Transport, Place::ToServer] {
                            share.set(place, thread * 1000 + round);
                            share.add(place, 10_000);
                            share.has_too_much(0);
                            share.may_wait(0, 0);
                            share.remove(place, 5000);
                        }
                    }
                });
            }
        });
        let sums = [true, false].map(|kind| budget.sum(kind).load(Ordering::Relaxed));
        assert_eq!((sums, budget.shares.lock().len()), ([0, 0], 0));
    }
}
