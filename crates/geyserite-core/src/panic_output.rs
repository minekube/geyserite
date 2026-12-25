//! Prints panics to stderr, on a thread of its own.
//!
//! No Java counterpart: `eprintln!` waits for whoever reads stderr, and panics if nobody does. A panic
//! in a panic ends the program, while one alone only ends the task it is in.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::Arc;
use std::time::Duration;

/// How many wait at most. The next ones are not printed.
const WAITING: usize = 16;
/// How long a panic waits until it is printed, as the program can end right after it.
const PATIENCE: Duration = Duration::from_secs(1);

pub(crate) struct PanicOutput {
    texts: SyncSender<(String, SyncSender<()>)>,
    /// Whether nobody seems to read. Then the next panics do not wait at all.
    stuck: Arc<AtomicBool>,
}

impl PanicOutput {
    pub(crate) fn start(mut print: impl FnMut(String) + Send + 'static) -> Self {
        let (texts, waiting) = sync_channel::<(String, SyncSender<()>)>(WAITING);
        let stuck = Arc::new(AtomicBool::new(false));
        let printed_one = stuck.clone();
        let printing = std::thread::Builder::new().name("panics".to_owned()).spawn(move || {
            for (text, printed) in waiting {
                print(text);
                printed_one.store(false, Ordering::Release);
                // It may have stopped waiting
                let _ = printed.try_send(());
            }
        });
        if let Err(error) = printing {
            tracing::warn!("Panics will not be printed: {error}");
        }
        Self { texts, stuck }
    }

    /// Returns once `text` is printed, or if that takes too long.
    pub(crate) fn print(&self, text: String) {
        let (sender, printed) = sync_channel(1);
        let is_stuck = self.stuck.load(Ordering::Acquire);
        if self.texts.try_send((text, sender)).is_ok() && !is_stuck && printed.recv_timeout(PATIENCE).is_err() {
            self.stuck.store(true, Ordering::Release);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::time::Instant;

    use super::*;

    #[test]
    fn a_panic_only_waits_for_somebody_who_reads() {
        let (go_on, stopped) = channel::<()>();
        let (sender, printed) = channel();
        let output = PanicOutput::start(move |text| {
            // Until somebody reads again
            let _ = stopped.recv();
            sender.send(text).unwrap();
        });
        let started = Instant::now();
        for number in 0..100 {
            output.print(number.to_string());
        }
        assert!(started.elapsed() < Duration::from_secs(20), "{:?}", started.elapsed());

        drop(go_on);
        let texts: Vec<_> = (0..=WAITING).map(|_| printed.recv_timeout(Duration::from_secs(10)).unwrap()).collect();
        assert_eq!(texts, (0..=WAITING).map(|number| number.to_string()).collect::<Vec<_>>());
        output.stuck.store(false, Ordering::Release);
        output.print("read again".to_owned());
        // Without waiting for it, as it is printed already
        assert_eq!(printed.try_recv().unwrap(), "read again");
    }
}
