//! How long the code of a test or a benchmark works, on a busy machine too

#[cfg(unix)]
use std::time::Duration;

#[cfg(windows)]
pub use geyserite_windows::process::thread_time;

/// The processor time of this thread. The clock would also count the time that the thread waits for others.
#[cfg(unix)]
pub fn thread_time() -> Duration {
    let mut time = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: it only writes to `time`
    let result = unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut time) };
    assert_eq!(result, 0);
    Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
}
