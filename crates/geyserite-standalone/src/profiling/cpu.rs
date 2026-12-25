//! Samples the stacks of all threads that are running

use std::time::Duration;

use pprof::protos::Message;
use pprof::ProfilerGuardBuilder;

/// Samples per second. Not a round number, as those line up with timers.
const FREQUENCY: i32 = 199;
/// It is not safe to walk the stack while one of these runs, see the README of pprof
const NOT_SAMPLED: [&str; 4] = ["libc", "libgcc", "pthread", "vdso"];

pub struct CpuProfile {
    /// An SVG
    pub flamegraph: Vec<u8>,
    /// For the pprof tool, not compressed
    pub pprof: Vec<u8>,
}

/// Blocks for this long. Only one recording can run at a time.
pub fn record(duration: Duration) -> anyhow::Result<CpuProfile> {
    let guard = ProfilerGuardBuilder::default().frequency(FREQUENCY).blocklist(&NOT_SAMPLED).build()?;
    std::thread::sleep(duration);
    let report = guard.report().build()?;
    drop(guard);
    anyhow::ensure!(!report.data.is_empty(), "Nothing ran in this time");

    let mut flamegraph = Vec::new();
    report.flamegraph(&mut flamegraph)?;
    Ok(CpuProfile { flamegraph, pprof: report.pprof()?.encode_to_vec() })
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    use super::*;

    #[inline(never)]
    fn keep_the_processor_busy(stop: &AtomicBool) {
        while !stop.load(Ordering::Relaxed) {
            std::hint::spin_loop();
        }
    }

    #[test]
    fn shows_what_ran() {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = stop.clone();
        let thread = std::thread::spawn(move || keep_the_processor_busy(&stop_thread));
        let profile = record(Duration::from_millis(500));
        stop.store(true, Ordering::Relaxed);
        thread.join().unwrap();

        let profile = profile.unwrap();
        let svg = String::from_utf8(profile.flamegraph).unwrap();
        assert!(svg.contains("keep_the_processor_busy"));
        assert!(!profile.pprof.is_empty());
    }
}
