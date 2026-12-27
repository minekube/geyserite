//! One limit for everything that is on its way to all clients
//!
//! No Java counterpart: there every connection keeps what it sent until the client has it, and the heap is large enough.
//! What a single client may have is limited in `upstream`, but for a hundred of them that is more than a small container
//! has. It happens when all of them answer late at once, as after the program got no processor for a while.
//!
//! As long as all together have less than the limit, nobody notices it. Then everybody may still have what they need
//! to get as much as before: what they confirmed lately, for some times the way there and back. A client that confirms
//! nothing gets little more. What it doesn't get waits compressed, and in a file if there is one.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Weak};
use std::time::{Duration, Instant};

use parking_lot::Mutex;

/// The part of the memory limit that may be on its way
const PART: u64 = 20;

/// What each client can always have, which gets less with many of them
const LEAST: usize = 16 * 1024;
const LEAST_WITH_FEW: usize = 32 * 1024;

/// The most that a client may usually have, see `upstream`
const MOST_USUALLY: usize = 640 * 1024;

/// For how long it is counted what a client confirmed, twice
const HALF: Duration = Duration::from_millis(500);

/// How long a level stays as it is
const LEVEL_AGE: Duration = Duration::from_millis(2);

/// What all clients have together
pub(super) struct Pool {
    /// None if nobody limits the memory
    limit: Option<usize>,
    bytes: AtomicUsize,
    clients: Mutex<Clients>,
}

#[derive(Default)]
struct Clients {
    all: Vec<Weak<Client>>,
    /// The most that somebody may need, and when that was calculated
    level: Option<(usize, Instant)>,
}

#[derive(Default)]
struct Client {
    /// On its way and not sent yet, in the transport
    bytes: AtomicUsize,
    /// What it needs so that it doesn't get slower
    needs: AtomicUsize,
    /// Everything that it ever confirmed
    confirmed: AtomicU64,
    lately: Mutex<Lately>,
}

/// How much a client confirmed lately
#[derive(Default)]
struct Lately {
    since: Option<Instant>,
    /// Everything before that
    before: u64,
    /// In the half second before
    last_half: u64,
}

impl Lately {
    /// How much it was in about one second
    fn in_a_second(&mut self, confirmed: u64, now: Instant) -> u64 {
        let since = *self.since.get_or_insert(now);
        let elapsed = now.saturating_duration_since(since);
        let bytes = confirmed.saturating_sub(self.before);
        if elapsed < HALF {
            return self.last_half + bytes;
        }
        // If nobody looked for longer, only the part of a half second counts
        self.last_half = (bytes as f64 * HALF.as_secs_f64() / elapsed.as_secs_f64()) as u64;
        (self.since, self.before) = (Some(now), confirmed);
        self.last_half * 2
    }
}

static ALL: LazyLock<Pool> = LazyLock::new(|| Pool::new(crate::memory::limit()));

impl Pool {
    pub fn new(memory_limit: Option<u64>) -> Self {
        let limit = memory_limit.map(|limit| usize::try_from(limit / PART).unwrap_or(usize::MAX));
        Self { limit, bytes: AtomicUsize::new(0), clients: Mutex::default() }
    }

    /// What all clients have
    #[cfg(test)]
    pub fn bytes(&self) -> usize {
        self.bytes.load(Ordering::Relaxed)
    }

    fn has_less_left_than(&self, bytes: usize) -> bool {
        self.limit.is_some_and(|limit| limit.saturating_sub(self.bytes.load(Ordering::Relaxed)) < bytes)
    }

    /// The most that somebody may need so that all of them fit, and what each can always have
    fn level(&self, limit: usize, now: Instant) -> (usize, usize) {
        let mut clients = self.clients.lock();
        // Half of it stays for those who confirm something, however many there are who don't
        let least = (limit / 2 / clients.all.len().max(1)).clamp(LEAST, LEAST_WITH_FEW);
        if let Some((level, calculated)) = clients.level {
            if now.saturating_duration_since(calculated) < LEVEL_AGE {
                return (level, least);
            }
        }
        let needs =
            clients.all.iter().filter_map(Weak::upgrade).map(|client| client.needs.load(Ordering::Relaxed).max(least));
        let level = level_of(needs.collect(), limit);
        clients.level = Some((level, now));
        (level, least)
    }
}

/// How much each may have so that all of them together have no more than there is room for
fn level_of(mut needs: Vec<usize>, room: usize) -> usize {
    needs.sort_unstable();
    let mut left = room;
    for (index, bytes) in needs.iter().enumerate() {
        let share = left / (needs.len() - index);
        if *bytes > share {
            return share;
        }
        left -= bytes;
    }
    usize::MAX
}

/// What one client has of it. When it is dropped, everything is given back.
pub(super) struct OnItsWay {
    client: Arc<Client>,
    pool: &'static Pool,
}

impl OnItsWay {
    pub fn of_all() -> Self {
        Self::of(&ALL)
    }

    pub fn of(pool: &'static Pool) -> Self {
        let client = Arc::<Client>::default();
        if pool.limit.is_some() {
            pool.clients.lock().all.push(Arc::downgrade(&client));
        }
        Self { client, pool }
    }

    /// Whether somebody could already get less than usual, as all clients together have nearly as much as they may
    pub fn is_nearly_full(&self) -> bool {
        self.pool.has_less_left_than(MOST_USUALLY)
    }

    /// Tells how much the transport has of `handed_over`, which is everything that it ever got
    pub fn count(&self, bytes: usize, handed_over: u64, round_trip: Duration) {
        self.count_at(bytes, handed_over, round_trip, Instant::now());
    }

    fn count_at(&self, bytes: usize, handed_over: u64, round_trip: Duration, now: Instant) {
        if self.pool.limit.is_none() {
            return;
        }
        let before = self.client.bytes.swap(bytes, Ordering::Relaxed);
        // Wraps around if it is less now
        self.pool.bytes.fetch_add(bytes.wrapping_sub(before), Ordering::Relaxed);

        // What the datagrams have besides the message isn't in it, so it can seem to become less
        let confirmed = handed_over.saturating_sub(bytes as u64);
        let confirmed = self.client.confirmed.fetch_max(confirmed, Ordering::Relaxed).max(confirmed);
        let in_a_second = self.client.lately.lock().in_a_second(confirmed, now);
        // More than it has on its way at this speed, so that it can also get faster
        let time = (round_trip * 3 + Duration::from_millis(50)).min(Duration::from_secs(1));
        self.client.needs.store((in_a_second as f64 * time.as_secs_f64()) as usize, Ordering::Relaxed);
    }

    /// How much the transport may have for this client, `usually` as long as there is room for everybody. Before all of
    /// the room is used, whoever needs little only gets what is left of it: if everybody is late at once, all of them
    /// would take as much as usual in the same moment.
    pub fn may_have(&self, usually: usize) -> usize {
        let Some(limit) = self.pool.limit else { return usually };
        let left = limit.saturating_sub(self.pool.bytes.load(Ordering::Relaxed));
        if left >= usually {
            return usually;
        }
        let (level, least) = self.pool.level(limit, Instant::now());
        usually.min(self.client.needs.load(Ordering::Relaxed).min(level).max(left).max(least))
    }
}

impl Drop for OnItsWay {
    fn drop(&mut self) {
        self.pool.bytes.fetch_sub(self.client.bytes.load(Ordering::Relaxed), Ordering::Relaxed);
        if self.pool.limit.is_some() {
            let mut clients = self.pool.clients.lock();
            clients.all.retain(|other| !std::ptr::eq(other.as_ptr(), Arc::as_ptr(&self.client)));
            if clients.all.capacity() > 64 && clients.all.capacity() / 4 > clients.all.len() {
                clients.all.shrink_to_fit();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KIB: usize = 1024;
    const USUALLY: usize = MOST_USUALLY;

    fn pool(memory_limit: Option<u64>) -> &'static Pool {
        Box::leak(Box::new(Pool::new(memory_limit)))
    }

    /// A client that confirms so many bytes a second for two seconds, and has this on its way at the end
    fn after_playing(client: &OnItsWay, speed: usize, round_trip: u64, bytes: usize, start: Instant) {
        for step in 0..=40 {
            let handed_over = bytes + speed * step / 20;
            let now = start + Duration::from_millis(50) * step as u32;
            client.count_at(bytes, handed_over as u64, Duration::from_millis(round_trip), now);
        }
    }

    #[test]
    fn nobody_notices_it_as_long_as_there_is_room() {
        for pool in [pool(None), pool(Some(1 << 30))] {
            let clients: Vec<_> = (0..70).map(|_| OnItsWay::of(pool)).collect();
            // They confirm nothing
            clients.iter().for_each(|client| client.count(USUALLY, USUALLY as u64, Duration::ZERO));
            assert!(clients.iter().all(|client| client.may_have(USUALLY) == USUALLY));
        }
    }

    #[test]
    fn nobody_gets_more_than_what_is_left() {
        let pool = pool(Some(60 << 20));
        let limit = pool.limit.unwrap();
        let (first, second) = (OnItsWay::of(pool), OnItsWay::of(pool));
        first.count(limit - 100 * KIB, 0, Duration::ZERO);
        assert_eq!(second.may_have(USUALLY), 100 * KIB);
        first.count(limit - KIB, 0, Duration::ZERO);
        assert_eq!(second.may_have(USUALLY), LEAST_WITH_FEW);
        assert!(!pool.has_less_left_than(KIB));
    }

    #[test]
    fn a_client_far_away_stays_as_fast_while_others_answer_nothing() {
        let pool = pool(Some(60 << 20));
        let start = Instant::now();
        let (far, near) = (OnItsWay::of(pool), OnItsWay::of(pool));
        let silent: Vec<_> = (0..98).map(|_| OnItsWay::of(pool)).collect();
        silent.iter().for_each(|client| client.count_at(64 * KIB, 64 * KIB as u64, Duration::from_millis(50), start));
        // 1 MB a second needs 200 KB on their way with 200 ms
        after_playing(&far, 1_000_000, 200, 200_000, start);
        after_playing(&near, 1_000_000, 2, 2_000, start);
        assert!(pool.has_less_left_than(1));
        assert!((500_000..=USUALLY).contains(&far.may_have(USUALLY)), "{}", far.may_have(USUALLY));
        assert!((40_000..70_000).contains(&near.may_have(USUALLY)), "{}", near.may_have(USUALLY));
        for client in &silent {
            assert!((LEAST..=LEAST_WITH_FEW).contains(&client.may_have(USUALLY)));
        }
    }

    #[test]
    fn everybody_together_has_no_more_than_the_limit() {
        let pool = pool(Some(60 << 20));
        let start = Instant::now();
        let clients: Vec<_> = (0..100).map(|_| OnItsWay::of(pool)).collect();
        clients.iter().for_each(|client| after_playing(client, 2_000_000, 200, 400_000, start));
        let all: usize = clients.iter().map(|client| client.may_have(USUALLY)).sum();
        let limit = pool.limit.unwrap();
        assert!((limit / 2..=limit + 100).contains(&all), "{all} of {limit}");
        drop(clients);
        assert_eq!((pool.bytes.load(Ordering::Relaxed), pool.clients.lock().all.len()), (0, 0));
    }

    #[test]
    fn what_was_confirmed_long_ago_does_not_count() {
        let mut lately = Lately::default();
        let start = Instant::now();
        let mut at =
            |milliseconds, confirmed| lately.in_a_second(confirmed, start + Duration::from_millis(milliseconds));
        assert_eq!(at(0, 0), 0);
        assert_eq!((1..=20).map(|step| at(step * 50, step * 5000)).last(), Some(100_000));
        // Two seconds without a processor, and nothing was confirmed
        assert_eq!(at(3000, 100_000), 0);
        // Everything that came in that time counts as if it had come evenly
        assert_eq!(at(5000, 300_000), 100_000);
        assert_eq!(at(5100, 310_000), 60_000);
    }
}
