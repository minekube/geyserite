//! How late the players answer what the Java server asks them, second by second

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::time::{interval, Instant};

use super::time;

/// A vanilla server sends away who hasn't answered the last question when it asks the next one, 15 seconds later
const TOO_LATE: Duration = Duration::from_secs(15);

/// For each player when the oldest question without an answer was due. It can be in the future.
///
/// Not when it was sent: if the proxy doesn't read, the next questions of this test wait until it does. Those of a real
/// server lie in its queue, and it counts from the moment it asked.
#[derive(Default)]
pub struct Answers(Mutex<HashMap<usize, Instant>>);

/// What was asked and is not answered yet
pub struct Questions {
    player: usize,
    answers: Arc<Answers>,
    waiting: VecDeque<Instant>,
}

impl Answers {
    pub fn of(self: &Arc<Self>, player: usize) -> Questions {
        Questions { player, answers: self.clone(), waiting: VecDeque::new() }
    }

    /// Prints a line every second as long as somebody plays
    pub async fn print(self: Arc<Self>) {
        println!(
            "late: time players, how long the oldest question waits: middle, longest, players above 1 s, above 15 s"
        );
        let mut seconds = interval(Duration::from_secs(1));
        loop {
            seconds.tick().await;
            let now = Instant::now();
            let mut late: Vec<_> = {
                let due = self.0.lock().unwrap_or_else(PoisonError::into_inner);
                due.values().map(|due| now.saturating_duration_since(*due)).collect()
            };
            late.sort_unstable();
            if let Some(longest) = late.last() {
                let above = |least: Duration| late.iter().filter(|late| **late > least).count();
                let (middle, longest) = (late[late.len() / 2].as_millis(), longest.as_millis());
                let (slow, too_late) = (above(Duration::from_secs(1)), above(TOO_LATE));
                println!("late: {} {} {middle} {longest} {slow} {too_late}", time(), late.len());
            }
        }
    }
}

impl Questions {
    pub fn asked(&mut self, due: Instant) {
        self.waiting.push_back(due);
        self.note(self.waiting[0]);
    }

    /// The answers come in the order of the questions, and the next one is due after `pause`
    pub fn answered(&mut self, pause: Duration) {
        if let Some(due) = self.waiting.pop_front() {
            self.note(self.waiting.front().copied().unwrap_or(due + pause));
        }
    }

    fn note(&self, due: Instant) {
        self.answers.0.lock().unwrap_or_else(PoisonError::into_inner).insert(self.player, due);
    }
}

impl Drop for Questions {
    fn drop(&mut self) {
        self.answers.0.lock().unwrap_or_else(PoisonError::into_inner).remove(&self.player);
    }
}
