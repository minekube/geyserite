//! Ends the program if threads wait for each other for ever, and says where. Otherwise a test only sees that
//! something doesn't happen, or nothing at all.
//!
//! Only the proxy of the hostile and the live tests has this, as every lock writes down who has it. It knows the
//! locks of `parking_lot`, but neither those of `std` and `tokio` nor what waits for a channel.
//!
//! No Java counterpart: the JVM shows such threads itself, in a thread dump.

#[cfg(not(debug_assertions))]
compile_error!("`deadlock-detection` is only for tests, a release must not have it");

use std::fmt::Write;
use std::path::Path;
use std::thread;
use std::time::Duration;

use backtrace::BacktraceFrame;
use parking_lot::deadlock::check_deadlock;

const INTERVAL: Duration = Duration::from_secs(2);

const OWN_CRATES: [&str; 3] = ["geyserite", "bedrock_protocol_rs", "rak_rs"];

pub fn watch() -> std::io::Result<()> {
    let watching = || loop {
        thread::sleep(INTERVAL);
        if let Some(report) = report() {
            #[expect(clippy::print_stderr, reason = "the log has locks as well")]
            {
                eprintln!("{report}");
            }
            std::process::abort();
        }
    };
    thread::Builder::new().name("deadlocks".to_owned()).spawn(watching)?;
    Ok(())
}

/// What the threads do that wait for each other, or for themselves. Each deadlock is only found once.
fn report() -> Option<String> {
    let deadlocks = check_deadlock();
    if deadlocks.is_empty() {
        return None;
    }
    let mut report = String::new();
    for threads in deadlocks {
        let _ = write!(report, "DEADLOCK of {} threads, the innermost call is the first one:", threads.len());
        for thread in &threads {
            let _ = write!(report, "\n  {:?}", thread.thread_id());
            for symbol in thread.backtrace().frames().iter().flat_map(BacktraceFrame::symbols) {
                let name = symbol.name().map(|name| format!("{name:#}")).unwrap_or_default();
                if let Some((file, line)) = symbol.filename().zip(symbol.lineno()) {
                    let Some(file) = own_file(file) else { continue };
                    let _ = write!(report, "\n    {file}:{line} {name}");
                } else if OWN_CRATES.iter().any(|it| name.contains(it)) {
                    // Built without debug information
                    let _ = write!(report, "\n    {name}");
                }
            }
        }
    }
    Some(report)
}

/// The path below `crates`, for a file of this repository. A hundred other calls are around ours.
fn own_file(file: &Path) -> Option<String> {
    let file = file.to_string_lossy();
    let below = file.rsplit_once("/crates/").map(|(_, below)| below).or_else(|| file.strip_prefix("crates/"))?;
    Some(below.to_owned())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use parking_lot::RwLock;

    use super::*;

    #[test]
    fn a_lock_that_is_read_twice_while_somebody_wants_to_write_is_found() {
        assert_eq!(report(), None);
        let lock = Arc::new(RwLock::new(()));
        let wait = || thread::sleep(Duration::from_millis(200));
        let read = |lock: &RwLock<()>| *lock.read();
        thread::spawn({
            let lock = lock.clone();
            move || {
                let _reads = lock.read();
                wait();
                read(&lock);
            }
        });
        thread::sleep(Duration::from_millis(50));
        thread::spawn(move || *lock.write());
        wait();
        wait();
        let report = report().unwrap();
        assert!(report.starts_with("DEADLOCK of 1 threads"), "{report}");
        // The files are only known with debug information
        assert!(report.contains("geyserite::deadlocks::tests::"), "{report}");
    }
}
