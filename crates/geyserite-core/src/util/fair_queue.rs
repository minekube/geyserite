//! Lets only a few things happen at once, and those who wait take turns
//!
//! No Java counterpart: Geyser uses a thread pool for this, where whoever asks for a lot makes all
//! others wait.

use std::collections::VecDeque;

use parking_lot::Mutex;
use tokio::sync::oneshot;

pub struct FairQueue {
    limit: usize,
    state: Mutex<State>,
}

struct State {
    running: usize,
    /// Whose turn it is next comes first. Each has their own queue, which is never empty.
    waiting: VecDeque<(u64, VecDeque<oneshot::Sender<Permit>>)>,
}

/// Whoever is next may go on once it is dropped
pub struct Permit(&'static FairQueue);

impl FairQueue {
    pub const fn new(limit: usize) -> Self {
        Self { limit, state: Mutex::new(State { running: 0, waiting: VecDeque::new() }) }
    }

    /// Waits until it is the turn of the owner
    pub async fn acquire(&'static self, owner: u64) -> Permit {
        let turn = {
            let mut state = self.state.lock();
            if state.running < self.limit {
                state.running += 1;
                return Permit(self);
            }
            let (sender, turn) = oneshot::channel();
            match state.waiting.iter_mut().find(|(other, _)| *other == owner) {
                Some((_, queue)) => queue.push_back(sender),
                None => state.waiting.push_back((owner, VecDeque::from([sender]))),
            }
            turn
        };
        turn.await.expect("nobody is taken out of the queue without a permit")
    }

    fn next(&self) -> Option<oneshot::Sender<Permit>> {
        let mut state = self.state.lock();
        let Some((owner, mut queue)) = state.waiting.pop_front() else {
            state.running -= 1;
            return None;
        };
        let next = queue.pop_front();
        if !queue.is_empty() {
            state.waiting.push_back((owner, queue));
        }
        next
    }
}

impl Drop for Permit {
    #[expect(clippy::mem_forget, reason = "this loop already passes it on")]
    fn drop(&mut self) {
        while let Some(next) = self.0.next() {
            match next.send(Permit(self.0)) {
                Ok(()) => return,
                // Stopped to wait, so the next one gets it
                Err(permit) => std::mem::forget(permit),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    #[tokio::test]
    async fn who_asks_for_a_lot_does_not_make_the_others_wait() {
        static QUEUE: FairQueue = FairQueue::new(2);
        let order = Arc::new(Mutex::new(Vec::new()));
        let running = [QUEUE.acquire(1).await, QUEUE.acquire(1).await];
        let mut tasks = Vec::new();
        for owner in [1, 1, 1, 1, 2, 3, 2] {
            let order = order.clone();
            tasks.push(tokio::spawn(async move {
                let _permit = QUEUE.acquire(owner).await;
                order.lock().push(owner);
            }));
            tokio::task::yield_now().await;
        }
        // Who gives up is skipped
        tasks.remove(0).abort();
        tokio::task::yield_now().await;
        assert!(order.lock().is_empty());
        drop(running);
        for task in tasks {
            task.await.unwrap();
        }
        assert_eq!(*order.lock(), [2, 3, 1, 2, 1, 1]);
        assert_eq!(QUEUE.state.lock().running, 0);
    }
}
