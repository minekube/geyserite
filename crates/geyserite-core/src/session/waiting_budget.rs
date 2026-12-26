//! One budget for everything that waits for the clients and the servers of all players
//!
//! No Java counterpart: there it all is in one heap that an administrator makes large enough. Here every player has
//! limits of their own, but together these are far more than a small container has. While all of it fits, nobody
//! notices this. If it doesn't, there is a level so that it would fit if nobody had more than that, and the servers
//! of the players above it have to wait earlier. So whoever has the most waits first, and who has little never does.
//! Nobody has to leave because of it.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use super::GeyserSession;
use crate::geyser::Geyser;

/// The part of the memory limit that may wait. Without a limit there is no budget.
const PART: u64 = 4;

/// Even if there are very many players with much, each may have what a slow client needs to get on
const LOWEST_LEVEL: usize = 256 * 1024;

const CHECK_INTERVAL: Duration = Duration::from_millis(100);

static BUDGET: LazyLock<Option<usize>> =
    LazyLock::new(|| crate::memory::limit().map(|limit| usize::try_from(limit / PART).unwrap_or(usize::MAX)));

/// How much a player may have waiting before others have to wait for them
static LEVEL: AtomicUsize = AtomicUsize::new(usize::MAX);

/// Looks how much waits if that is due. Called in the ticks of all players. No session may be locked.
pub(super) fn check() {
    static STARTED: LazyLock<Instant> = LazyLock::new(Instant::now);
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let Some(budget) = *BUDGET else { return };
    let (now, due) = (STARTED.elapsed().as_millis() as u64, NEXT.load(Ordering::Relaxed));
    let next = now + CHECK_INTERVAL.as_millis() as u64;
    if now < due || NEXT.compare_exchange(due, next, Ordering::Relaxed, Ordering::Relaxed).is_err() {
        return;
    }
    let Some(geyser) = Geyser::try_instance() else { return };
    let sessions = geyser.session_manager().all_sessions();
    let level = level(sessions.iter().map(|session| session.all_waiting_bytes()).collect(), budget);
    let before = LEVEL.swap(level, Ordering::Relaxed);
    if (before == usize::MAX) != (level == usize::MAX) {
        tracing::debug!("The level for what may wait for a player changed from {before} to {level} bytes");
    }
}

/// How much each may have so that all of them together have no more than the budget
fn level(mut waiting: Vec<usize>, budget: usize) -> usize {
    if waiting.iter().sum::<usize>() <= budget {
        return usize::MAX;
    }
    waiting.sort_unstable();
    let mut left = budget;
    for (index, bytes) in waiting.iter().enumerate() {
        let share = left / (waiting.len() - index);
        if *bytes > share {
            return share.max(LOWEST_LEVEL);
        }
        left -= bytes;
    }
    usize::MAX
}

impl GeyserSession {
    /// Everything that waits for this player, their client or their server
    fn all_waiting_bytes(&self) -> usize {
        let to_server = self.downstream().read().as_ref().map_or(0, super::super::network::downstream::DownstreamSession::queued_bytes);
        self.event_loop().waiting_bytes() + self.upstream().read().unsent_bytes_in_memory() + to_server
    }

    /// How much may wait in one direction before the other end has to wait, which is `usually` while everything fits
    pub(crate) fn may_wait(&self, usually: usize) -> usize {
        usually.min(LEVEL.load(Ordering::Relaxed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: usize = 1024 * 1024;

    /// What waits if everybody has at most what the level allows
    fn total(waiting: &[usize], level: usize) -> usize {
        waiting.iter().map(|bytes| *bytes.min(&level)).sum()
    }

    #[test]
    fn nobody_waits_while_everything_fits() {
        assert_eq!(level(vec![], 0), usize::MAX);
        assert_eq!(level(vec![16 * MIB], 16 * MIB), usize::MAX);
        assert_eq!(level(vec![15 * MIB, MIB], 16 * MIB), usize::MAX);
    }

    #[test]
    fn who_has_the_most_waits_first() {
        // Only the one with 16 MiB
        let waiting = [16 * MIB, 2 * MIB, MIB, 0];
        let allowed = level(waiting.to_vec(), 16 * MIB);
        assert_eq!(allowed, 13 * MIB);
        assert_eq!(total(&waiting, allowed), 16 * MIB);
        // Two of them, so far that they have the same
        let waiting = [10 * MIB, 9 * MIB, 2 * MIB];
        let allowed = level(waiting.to_vec(), 16 * MIB);
        assert_eq!(allowed, 7 * MIB);
        assert_eq!(total(&waiting, allowed), 16 * MIB);
    }

    #[test]
    fn many_slow_clients_fit_into_a_small_container() {
        // 62 with 4 MiB each were 248 MiB. A quarter of 64 MiB are 16.
        let mut waiting = vec![4 * MIB; 62];
        waiting.extend([10_000; 38]);
        let allowed = level(waiting.clone(), 16 * MIB);
        assert!(total(&waiting, allowed) <= 16 * MIB, "{allowed}");
        assert!(allowed >= LOWEST_LEVEL && allowed > 10_000);
        // Nobody gets less than they need to get on
        assert_eq!(level(vec![MIB; 1000], 16 * MIB), LOWEST_LEVEL);
    }

    #[tokio::test]
    async fn everything_that_waits_for_a_player_counts() {
        let session = GeyserSession::shared_for_test().await;
        assert_eq!(session.all_waiting_bytes(), 0);
        session.start_event_loop();
        session.execute_packet_in_event_loop(1000, |_| {});
        let translating = session.all_waiting_bytes();
        assert!(translating >= 1000);
        assert!(session.upstream().read().send(bytes::Bytes::from(vec![5; 2000])));
        assert!(session.all_waiting_bytes() >= translating + 2000);
        assert_eq!(session.may_wait(4 * MIB), 4 * MIB);
        assert!(!super::super::slow_client::reading_waits(false, 2 * MIB, 4 * MIB, Duration::ZERO));
        assert!(super::super::slow_client::reading_waits(false, 2 * MIB, LOWEST_LEVEL, Duration::ZERO));
        // Even then the server only waits as long as its keep alive packets can
        assert!(!super::super::slow_client::reading_waits(true, 16 * MIB, LOWEST_LEVEL, Duration::from_secs(10)));
    }
}
