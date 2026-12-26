//! Places for work that needs a lot of memory, of which there are only a few for all players
//!
//! No Java counterpart: Geyser works for all players at the same time, and its heap grows with that.

use std::future::Future;
use std::pin::pin;
use std::time::Duration;

use tokio::sync::SemaphorePermit;
use tokio::time::timeout;

/// Whoever isn't done after this time gives the place to the next one, as something else must hold them up
pub(crate) const LONGEST_IN_WORK: Duration = Duration::from_secs(1);

/// Does the work, and gives the place back once that is done or takes too long
pub(crate) async fn in_place<T>(place: Option<SemaphorePermit<'_>>, work: impl Future<Output = T>) -> T {
    let mut work = pin!(work);
    if place.is_some() {
        if let Ok(done) = timeout(LONGEST_IN_WORK, work.as_mut()).await {
            return done;
        }
        drop(place);
    }
    work.await
}

#[cfg(test)]
mod tests {
    use tokio::sync::Semaphore;

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn nobody_keeps_a_place_for_long() {
        let places = Semaphore::new(1);
        let (started, place) = (tokio::time::Instant::now(), || places.try_acquire().ok());
        assert_eq!(in_place(place(), async { places.available_permits() }).await, 0);
        assert_eq!(places.available_permits(), 1);

        let slow = async {
            let _next = places.acquire().await.unwrap();
            started.elapsed()
        };
        assert_eq!(in_place(place(), slow).await, LONGEST_IN_WORK);
        assert_eq!(places.available_permits(), 1);
    }
}
