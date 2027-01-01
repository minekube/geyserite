//! How much work a client can cause by saying where it is
//!
//! No Java counterpart: Geyser always shows the client the real positions.

use std::time::Duration;

use tokio::time::Instant;

use super::FIRST_CHUNKS;

/// Everything is counted in chunks. So much a client can cause at once, which is for 20 moves with nobody around. Even in
/// the highest world that is enough from one end to the other, no matter how fast somebody is.
const MOST: f64 = 500.0;
/// So much more it can cause in every second, which is what somebody needs who falls in a usual tall world. The time is a
/// real one, as clients go on at their speed if the server has fewer ticks.
const PER_SECOND: f64 = 100.0;
/// Chunks that are farther away leave so much for the next moves.
const FOR_MOVES: f64 = 250.0;
/// All entities come again in every move, and so many are as much work as a chunk.
const ENTITIES_PER_CHUNK: f64 = 20.0;

/// What a client can still cause. It limits the work and not how fast somebody is: a server can make players as fast as it
/// likes, with an effect, an attribute or a vehicle.
pub struct Budget {
    left: f64,
    at: Instant,
}

impl Default for Budget {
    fn default() -> Self {
        Self { left: MOST, at: Instant::now() }
    }
}

impl Budget {
    fn refill(&mut self) {
        let now = Instant::now();
        let time = now.saturating_duration_since(std::mem::replace(&mut self.at, now));
        self.left = (self.left + Duration::as_secs_f64(&time) * PER_SECOND).min(MOST);
    }

    /// Whether there is enough for a move with so many entities
    pub fn has_enough_for(&mut self, entities: usize) -> bool {
        self.refill();
        self.left >= work(entities)
    }

    /// How many of these chunks can come now. They count as sent.
    pub fn take_chunks(&mut self, most: usize) -> usize {
        self.refill();
        let chunks = most.min((self.left - FOR_MOVES).max(0.0) as usize);
        self.left -= chunks as f64;
        chunks
    }

    pub fn moved(&mut self, entities: usize) {
        self.refill();
        self.left = (self.left - work(entities)).max(0.0);
    }
}

/// With more entities than anybody has around them, one move at least has to be possible
fn work(entities: usize) -> f64 {
    (FIRST_CHUNKS as f64 + entities as f64 / ENTITIES_PER_CHUNK).min(MOST)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whoever has a large view gets hundreds of chunks after a move, and can need the next one before all are there.
    #[tokio::test(start_paused = true)]
    async fn chunks_leave_enough_for_the_next_moves() {
        let mut budget = Budget::default();
        assert_eq!(budget.take_chunks(1000), 250);
        assert_eq!(budget.take_chunks(1000), 0);
        for _ in 0..10 {
            assert!(budget.has_enough_for(0));
            budget.moved(0);
        }
        assert!(!budget.has_enough_for(0));
        tokio::time::advance(Duration::from_secs(1)).await;
        assert!(budget.has_enough_for(1000));
        assert!(!budget.has_enough_for(2000));
        tokio::time::advance(Duration::from_secs(60)).await;
        assert_eq!(budget.take_chunks(1000), 250);
        // There can be any number of entities
        assert!(!budget.has_enough_for(1_000_000));
        tokio::time::advance(Duration::from_secs(60)).await;
        assert!(budget.has_enough_for(1_000_000));
    }
}
