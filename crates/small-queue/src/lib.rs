//! A queue with many senders and one receiver, like the one of tokio, but with room only for what
//! waits. tokio's has room for at least 32, and keeps up to four times that after more came at once.
//!
//! No Java counterpart: it takes the place of a Rust library.

use std::collections::VecDeque;
use std::future::poll_fn;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::task::{Poll, Waker};

use parking_lot::Mutex;
pub use tokio::sync::mpsc::error::{SendError, TryRecvError, TrySendError};

/// An empty queue keeps room for so many. Otherwise each single one would need a new allocation.
const KEPT: usize = 4;

struct Shared<T> {
    state: Mutex<State<T>>,
    senders: AtomicUsize,
    maximum: usize,
}

struct State<T> {
    waiting: VecDeque<T>,
    receiver: Option<Waker>,
    is_closed: bool,
}

pub struct Sender<T>(Arc<Shared<T>>);

pub struct Receiver<T>(Arc<Shared<T>>);

/// A queue that takes any number
pub fn unbounded<T>() -> (Sender<T>, Receiver<T>) {
    bounded(usize::MAX)
}

/// A queue that takes at most so many at once
pub fn bounded<T>(maximum: usize) -> (Sender<T>, Receiver<T>) {
    let state = State { waiting: VecDeque::new(), receiver: None, is_closed: false };
    let shared = Arc::new(Shared { state: Mutex::new(state), senders: AtomicUsize::new(1), maximum });
    (Sender(shared.clone()), Receiver(shared))
}

impl<T> Sender<T> {
    pub fn send(&self, value: T) -> Result<(), SendError<T>> {
        self.try_send(value).map_err(|error| SendError(error.into_inner()))
    }

    pub fn try_send(&self, value: T) -> Result<(), TrySendError<T>> {
        let mut state = self.0.state.lock();
        if state.is_closed {
            return Err(TrySendError::Closed(value));
        }
        if state.waiting.len() >= self.0.maximum {
            return Err(TrySendError::Full(value));
        }
        state.waiting.push_back(value);
        let receiver = state.receiver.take();
        drop(state);
        // Without the lock, which the receiver needs at once
        if let Some(receiver) = receiver {
            receiver.wake();
        }
        Ok(())
    }

    /// Whether the receiver is gone
    pub fn is_closed(&self) -> bool {
        self.0.state.lock().is_closed
    }
}

impl<T> Clone for Sender<T> {
    fn clone(&self) -> Self {
        self.0.senders.fetch_add(1, Ordering::Relaxed);
        Self(self.0.clone())
    }
}

impl<T> Drop for Sender<T> {
    fn drop(&mut self) {
        if self.0.senders.fetch_sub(1, Ordering::AcqRel) == 1 {
            // It looks at the number with the lock, so it either sees it or left its waker
            let receiver = self.0.state.lock().receiver.take();
            if let Some(receiver) = receiver {
                receiver.wake();
            }
        }
    }
}

impl<T> Receiver<T> {
    /// `None` once everything was received and no sender is left. Nothing is lost if it is cancelled.
    pub async fn recv(&mut self) -> Option<T> {
        let next = poll_fn(|context| {
            match self.try_recv_or(|state| {
                if !state.receiver.as_ref().is_some_and(|waker| waker.will_wake(context.waker())) {
                    state.receiver = Some(context.waker().clone());
                }
            }) {
                Ok(value) => Poll::Ready(Some(value)),
                Err(TryRecvError::Disconnected) => Poll::Ready(None),
                Err(TryRecvError::Empty) => Poll::Pending,
            }
        });
        // Like tokio's own queue, so that a full one doesn't keep the thread from everybody else
        tokio::task::coop::cooperative(next).await
    }

    pub fn try_recv(&mut self) -> Result<T, TryRecvError> {
        self.try_recv_or(|_| {})
    }

    fn try_recv_or(&self, empty: impl FnOnce(&mut State<T>)) -> Result<T, TryRecvError> {
        let mut state = self.0.state.lock();
        if let Some(value) = state.waiting.pop_front() {
            if state.waiting.is_empty() && state.waiting.capacity() > KEPT {
                state.waiting = VecDeque::new();
            }
            return Ok(value);
        }
        if self.0.senders.load(Ordering::Acquire) == 0 {
            return Err(TryRecvError::Disconnected);
        }
        empty(&mut state);
        Err(TryRecvError::Empty)
    }

    pub fn is_empty(&self) -> bool {
        self.0.state.lock().waiting.is_empty()
    }
}

impl<T> Drop for Receiver<T> {
    fn drop(&mut self) {
        let mut state = self.0.state.lock();
        state.is_closed = true;
        let waiting = std::mem::take(&mut state.waiting);
        drop(state);
        // Without the lock, as something in it may have a sender of this queue
        drop(waiting);
    }
}

impl<T> std::fmt::Debug for Sender<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Sender")
    }
}

impl<T> std::fmt::Debug for Receiver<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Receiver")
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[tokio::test(flavor = "multi_thread", worker_threads = 3)]
    async fn everything_arrives_once_and_in_order() {
        const COUNT: u64 = 50_000;
        for _ in 0..5 {
            let (sender, mut receiver) = unbounded();
            for from in 0..4u64 {
                let sender = sender.clone();
                tokio::spawn(async move {
                    for number in 0..COUNT {
                        sender.send((from, number)).unwrap();
                        if number % 97 == 0 {
                            tokio::task::yield_now().await;
                        }
                    }
                });
            }
            drop(sender);
            let mut next = [0; 4];
            loop {
                // Cancelled again and again, as in a select
                let Ok(received) = tokio::time::timeout(Duration::from_micros(50), receiver.recv()).await else {
                    continue;
                };
                let Some((from, number)) = received else { break };
                assert_eq!(next[from as usize], number);
                next[from as usize] += 1;
            }
            assert_eq!(next, [COUNT; 4]);
        }
    }

    #[tokio::test]
    async fn the_end_of_one_side_is_known_to_the_other() {
        let (sender, mut receiver) = bounded(2);
        let waits = tokio::spawn(async move { (receiver.recv().await, receiver) });
        tokio::task::yield_now().await;
        drop(sender);
        let (nothing, _) = waits.await.unwrap();
        assert_eq!(nothing, None::<u8>);

        let (sender, receiver) = bounded::<Box<dyn Send>>(2);
        for _ in 0..2 {
            assert!(sender.try_send(Box::new(sender.clone())).is_ok());
        }
        assert!(matches!(sender.try_send(Box::new(0)), Err(TrySendError::Full(_))));
        // What waits has senders of the same queue
        drop(receiver);
        assert!(sender.is_closed() && sender.send(Box::new(0)).is_err());
        assert_eq!(sender.0.senders.load(Ordering::Relaxed), 1);
    }

    #[tokio::test]
    async fn an_empty_queue_needs_no_room() {
        let (sender, mut receiver) = unbounded();
        (0..1000).for_each(|number| sender.send(number).unwrap());
        for number in 0..1000 {
            assert_eq!(receiver.recv().await, Some(number));
        }
        assert!(sender.0.state.lock().waiting.capacity() <= KEPT);
    }
}
