//! Prints the lines of the log on a thread of its own.
//!
//! Whoever logs never waits for the reader of the terminal or pipe. Otherwise a reader that stopped would
//! stop every player as well.
//!
//! No Java counterpart: Log4j writes to the terminal from the thread that logs

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use parking_lot::{Condvar, Mutex, MutexGuard};

/// How much waits at most, in bytes. Then the oldest lines go.
const LIMIT: usize = 1024 * 1024;

/// Prints a line, for example above the command that is being typed.
pub type Printer = Box<dyn FnMut(String) + Send>;

#[derive(Clone)]
pub struct Printing(Arc<Queue>);

#[derive(Default)]
struct Queue {
    waiting: Mutex<Waiting>,
    changed: Condvar,
}

#[derive(Default)]
struct Waiting {
    lines: VecDeque<String>,
    size: usize,
    /// How many lines went before the first one that waits
    missing: usize,
    /// Whether a line was taken but is not printed yet
    printing: bool,
    /// What prints the next line, if not the same as before
    printer: Option<Printer>,
}

impl Printing {
    pub fn start(mut printer: Printer) -> std::io::Result<Self> {
        let queue = Arc::<Queue>::default();
        let waiting = queue.clone();
        std::thread::Builder::new().name("log".to_owned()).spawn(move || loop {
            let (line, other) = waiting.next();
            if let Some(other) = other {
                printer = other;
            }
            printer(line);
        })?;
        Ok(Self(queue))
    }

    pub fn print(&self, line: String) {
        self.0.add(line);
    }

    /// Uses `printer` for what is not printed yet.
    pub fn print_with(&self, printer: Printer) {
        self.0.waiting.lock().printer = Some(printer);
    }

    /// Waits until everything is printed, but not longer than `patience`.
    pub fn finish(&self, patience: Duration) {
        let mut waiting = self.0.waiting.lock();
        let is_busy = |waiting: &mut Waiting| waiting.printing || !waiting.lines.is_empty();
        self.0.changed.wait_while_for(&mut waiting, is_busy, patience);
    }
}

impl Queue {
    fn add(&self, line: String) {
        let mut waiting = self.waiting.lock();
        waiting.size += line.len();
        waiting.lines.push_back(line);
        while waiting.size > LIMIT {
            let Some(oldest) = waiting.lines.pop_front() else { break };
            waiting.size -= oldest.len();
            waiting.missing += 1;
        }
        self.changed.notify_all();
    }

    /// The next line, once there is one. The one before it is printed.
    fn next(&self) -> (String, Option<Printer>) {
        let mut waiting = self.waiting.lock();
        waiting.printing = false;
        self.changed.notify_all();
        self.changed.wait_while(&mut waiting, |waiting| waiting.missing == 0 && waiting.lines.is_empty());
        waiting.printing = true;
        let printer = waiting.printer.take();
        (take(waiting), printer)
    }
}

fn take(mut waiting: MutexGuard<Waiting>) -> String {
    if waiting.missing > 0 {
        let missing = std::mem::take(&mut waiting.missing);
        return format!("({missing} lines are missing here, as nobody read them in time)");
    }
    let line = waiting.lines.pop_front().unwrap_or_default();
    waiting.size -= line.len();
    line
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Instant;

    use super::*;

    #[test]
    fn prints_everything_in_order_before_the_end() {
        let (sender, printed) = mpsc::channel();
        let printing = Printing::start(Box::new(move |line| {
            std::thread::sleep(Duration::from_millis(1));
            sender.send(line).unwrap();
        }))
        .unwrap();
        for line in 0..50 {
            printing.print(line.to_string());
        }
        printing.finish(Duration::from_secs(10));
        assert_eq!(printed.try_iter().collect::<Vec<_>>(), (0..50).map(|line| line.to_string()).collect::<Vec<_>>());

        let (sender, printed) = mpsc::channel();
        printing.print_with(Box::new(move |line| sender.send(line).unwrap()));
        printing.print("above the prompt".to_owned());
        printing.finish(Duration::from_secs(10));
        assert_eq!(printed.try_iter().collect::<Vec<_>>(), ["above the prompt"]);
    }

    #[test]
    fn nobody_waits_for_a_reader_that_stopped() {
        let (go_on, stopped) = mpsc::channel::<()>();
        let (sender, printed) = mpsc::channel();
        let printing = Printing::start(Box::new(move |line| {
            // Until the test is over
            let _ = stopped.recv();
            sender.send(line).unwrap();
        }))
        .unwrap();
        let line = "x".repeat(16 * 1024);
        for _ in 0..1000 {
            printing.print(line.clone());
        }
        printing.print("last".to_owned());
        assert!(printing.0.waiting.lock().size <= LIMIT);
        let waiting = Instant::now();
        printing.finish(Duration::from_millis(50));
        assert!(waiting.elapsed() < Duration::from_secs(5));

        // It reads again
        drop(go_on);
        printing.finish(Duration::from_secs(10));
        let printed: Vec<_> = printed.try_iter().collect();
        assert_eq!(printed.last().unwrap(), "last");
        let missing = |line: &String| -> Option<usize> {
            line.strip_prefix('(')?.strip_suffix(" lines are missing here, as nobody read them in time)")?.parse().ok()
        };
        // At most the first line was taken before the others came
        let first = printed.iter().position(|line| missing(line).is_some()).unwrap();
        assert!(first <= 1, "{first}");
        // Told twice if the reader stopped while it was told for the first time, and more went after that
        let told: Vec<_> = printed.iter().filter_map(missing).collect();
        assert_eq!(told.iter().sum::<usize>() + printed.len() - told.len(), 1001, "{told:?}");
    }
}
