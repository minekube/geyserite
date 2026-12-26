//! What the process uses at the moment. The numbers say nothing about a single player.
//!
//! No Java counterpart: Geyser can be measured with the tools of the JVM.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crate::memory::{self, MemoryStatus};
use crate::util::byte_store;
use crate::Geyser;

static TICKS: TickTimes = TickTimes::new();

/// How long the ticks of all sessions took
struct TickTimes {
    count: AtomicU64,
    total: AtomicU64,
    slowest: AtomicU64,
}

impl TickTimes {
    const fn new() -> Self {
        Self { count: AtomicU64::new(0), total: AtomicU64::new(0), slowest: AtomicU64::new(0) }
    }

    fn add(&self, duration: Duration) {
        let nanoseconds = duration.as_nanos() as u64;
        self.count.fetch_add(1, Ordering::Relaxed);
        self.total.fetch_add(nanoseconds, Ordering::Relaxed);
        self.slowest.fetch_max(nanoseconds, Ordering::Relaxed);
    }

    /// The average and the slowest since the last call
    fn take(&self) -> (Duration, Duration) {
        let count = self.count.swap(0, Ordering::Relaxed);
        let total = self.total.swap(0, Ordering::Relaxed);
        let slowest = self.slowest.swap(0, Ordering::Relaxed);
        let average = total.checked_div(count).unwrap_or(0);
        (Duration::from_nanos(average), Duration::from_nanos(slowest))
    }
}

pub(crate) fn record_tick(duration: Duration) {
    TICKS.add(duration);
}

/// Every number is about all sessions together
#[derive(Debug, Default)]
pub struct ProcessStatistics {
    /// `None` if the system doesn't tell
    pub resident_bytes: Option<u64>,
    /// `None` if nothing limits the memory
    pub memory: Option<MemoryStatus>,
    /// Since the start of the process
    pub processor_time: Duration,
    pub sessions: usize,
    pub pending_sessions: usize,
    pub chunks: usize,
    /// The blocks of the chunks, each of them only once
    pub chunk_bytes: usize,
    /// The length of the file that has the ones which aren't read
    pub chunk_file_bytes: u32,
    pub entities: usize,
    /// Packets that wait to be sent to the Bedrock clients
    pub queued_to_clients: usize,
    /// The bytes that the clients don't have yet
    pub queued_bytes_to_clients: usize,
    /// The bytes that wait to be translated, mostly of the packets of the Java servers
    pub waiting_bytes: usize,
    /// Packets that wait to be sent to the Java servers
    pub queued_to_servers: usize,
    /// Since the numbers were asked for the last time
    pub average_tick: Duration,
    pub slowest_tick: Duration,
}

impl ProcessStatistics {
    pub fn now() -> Self {
        let (average_tick, slowest_tick) = TICKS.take();
        Self { average_tick, slowest_tick, ..Self::without_ticks() }
    }

    /// Everything but the ticks, which only count until somebody looks at them
    pub(crate) fn without_ticks() -> Self {
        let (chunk_bytes, chunk_file_bytes) = byte_store::statistics();
        let mut statistics = Self {
            resident_bytes: resident_bytes(),
            memory: memory::status(),
            chunk_bytes,
            chunk_file_bytes,
            processor_time: processor_time(),
            ..Self::default()
        };
        let Some(geyser) = Geyser::try_instance() else { return statistics };
        let sessions = geyser.session_manager().all_sessions();
        statistics.sessions = geyser.session_manager().session_count();
        statistics.pending_sessions = geyser.session_manager().size().saturating_sub(statistics.sessions);
        for session in sessions {
            statistics.chunks += session.chunk_cache().read().len();
            statistics.entities += session.entity_cache().read().len();
            statistics.queued_to_clients += session.upstream().read().queued();
            statistics.queued_bytes_to_clients += session.upstream().read().unsent_bytes();
            statistics.waiting_bytes += session.event_loop().waiting_bytes();
            statistics.queued_to_servers +=
                session.downstream().read().as_ref().map_or(0, |downstream| downstream.queued());
        }
        statistics
    }
}

impl fmt::Display for ProcessStatistics {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(bytes) = self.resident_bytes {
            writeln!(f, "Resident memory: {:.1} MiB", bytes as f64 / (1024.0 * 1024.0))?;
        }
        let mib = |bytes: usize| bytes as f64 / (1024.0 * 1024.0);
        if let Some(MemoryStatus { limit, used, is_short }) = self.memory {
            let what = if is_short { "what is free is given back" } else { "which is fine" };
            writeln!(f, "Memory limit: {:.1} of {:.1} MiB in use, {what}", mib(used as usize), mib(limit as usize))?;
        }
        writeln!(f, "Processor time: {:.1} s", self.processor_time.as_secs_f64())?;
        writeln!(f, "Sessions: {} ({} pending)", self.sessions, self.pending_sessions)?;
        writeln!(
            f,
            "Cached chunks: {}, {:.1} MiB in memory, {:.1} MiB in a file",
            self.chunks,
            self.chunk_bytes as f64 / (1024.0 * 1024.0),
            f64::from(self.chunk_file_bytes) / (1024.0 * 1024.0)
        )?;
        writeln!(f, "Entities: {}", self.entities)?;
        writeln!(f, "Packets waiting for clients: {}", self.queued_to_clients)?;
        writeln!(f, "Waiting for clients: {:.2} MiB", mib(self.queued_bytes_to_clients))?;
        writeln!(f, "Waiting to be translated: {:.2} MiB", mib(self.waiting_bytes))?;
        writeln!(f, "Packets waiting for servers: {}", self.queued_to_servers)?;
        writeln!(
            f,
            "Tick since the last time: {:.2} ms on average, {:.2} ms at most",
            self.average_tick.as_secs_f64() * 1000.0,
            self.slowest_tick.as_secs_f64() * 1000.0
        )
    }
}

#[cfg(target_os = "linux")]
pub(crate) fn resident_bytes() -> Option<u64> {
    let statm = std::fs::read_to_string("/proc/self/statm").ok()?;
    let pages: u64 = statm.split(' ').nth(1)?.parse().ok()?;
    // SAFETY: only reads a constant of the system
    let page_size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    Some(pages * u64::try_from(page_size).ok()?)
}

/// The footprint, which is what the activity monitor shows. macOS counts pages as resident that
/// were given back long ago.
#[cfg(target_os = "macos")]
pub(crate) fn resident_bytes() -> Option<u64> {
    let mut usage = std::mem::MaybeUninit::<libc::rusage_info_v4>::zeroed();
    // SAFETY: the buffer has the size of the version that is asked for
    let usage = unsafe {
        let result = libc::proc_pid_rusage(
            libc::getpid(),
            libc::RUSAGE_INFO_V4,
            usage.as_mut_ptr().cast(),
        );
        (result == 0).then(|| usage.assume_init())
    };
    usage.map(|usage| usage.ri_phys_footprint)
}

/// No Java counterpart, and other systems have no simple way to ask
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(crate) fn resident_bytes() -> Option<u64> {
    None
}

#[cfg(unix)]
fn usage() -> libc::rusage {
    let mut usage = std::mem::MaybeUninit::<libc::rusage>::zeroed();
    // SAFETY: getrusage fills the buffer, and zeros are valid if it doesn't
    unsafe {
        libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr());
        usage.assume_init()
    }
}

/// The most memory the process ever had
#[cfg(unix)]
pub(crate) fn peak_bytes() -> Option<u64> {
    // Only macOS tells bytes
    let unit = if cfg!(target_vendor = "apple") { 1 } else { 1024 };
    u64::try_from(usage().ru_maxrss).ok().filter(|peak| *peak > 0).map(|peak| peak * unit)
}

#[cfg(not(unix))]
pub(crate) fn peak_bytes() -> Option<u64> {
    None
}

#[cfg(unix)]
fn processor_time() -> Duration {
    let usage = usage();
    let duration = |time: libc::timeval| {
        Duration::from_secs(time.tv_sec as u64) + Duration::from_micros(time.tv_usec as u64)
    };
    duration(usage.ru_utime) + duration(usage.ru_stime)
}

#[cfg(not(unix))]
fn processor_time() -> Duration {
    Duration::ZERO
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_count_until_they_are_shown() {
        let ticks = TickTimes::new();
        ticks.add(Duration::from_millis(1));
        ticks.add(Duration::from_millis(5));
        assert_eq!(ticks.take(), (Duration::from_millis(3), Duration::from_millis(5)));
        assert_eq!(ticks.take(), (Duration::ZERO, Duration::ZERO));
    }

    #[test]
    fn the_system_knows_the_process() {
        let statistics = ProcessStatistics::now();
        if cfg!(any(target_os = "linux", target_os = "macos")) {
            assert!(statistics.resident_bytes.unwrap() > 1024 * 1024);
        }
        if cfg!(unix) {
            assert!(statistics.processor_time > Duration::ZERO);
        }
        assert!(statistics.to_string().contains("Sessions: "));
    }
}
