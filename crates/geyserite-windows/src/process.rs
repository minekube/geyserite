//! What this process uses, and how exact its clock is.
//!
//! No Java counterpart: the JVM asks Windows for this itself.

use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::time::Duration;

use windows_sys::Win32::Foundation::{FILETIME, HANDLE};
use windows_sys::Win32::Media::timeBeginPeriod;
use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThread, GetProcessHandleCount, GetProcessTimes, GetThreadTimes, OpenProcess,
    PROCESS_QUERY_LIMITED_INFORMATION,
};

use crate::check;

/// In bytes
#[derive(Debug, Clone, Copy)]
pub struct Memory {
    pub resident: u64,
    /// The most there ever was
    pub peak: u64,
}

pub fn memory() -> Option<Memory> {
    // SAFETY: it takes nothing, and the result is always valid
    memory_of(unsafe { GetCurrentProcess() })
}

/// The memory of another process, and how many files, connections and other things it has open. For tests
pub fn look_at(process: u32) -> io::Result<(Memory, u32)> {
    // SAFETY: it takes numbers, and only a valid handle gets an owner
    let process = unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process);
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        OwnedHandle::from_raw_handle(handle)
    };
    let mut open = 0;
    // SAFETY: the handle is open, and the result goes to `open`
    check(unsafe { GetProcessHandleCount(process.as_raw_handle(), &mut open) })?;
    Ok((memory_of(process.as_raw_handle()).ok_or_else(io::Error::last_os_error)?, open))
}

fn memory_of(process: HANDLE) -> Option<Memory> {
    let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let mut counters = PROCESS_MEMORY_COUNTERS { cb: size, ..Default::default() };
    // SAFETY: the buffer has the size that is told. A handle that is not open is an error
    let result = unsafe { GetProcessMemoryInfo(process, &mut counters, size) };
    (result != 0)
        .then_some(Memory { resident: counters.WorkingSetSize as u64, peak: counters.PeakWorkingSetSize as u64 })
}

type Times = unsafe extern "system" fn(HANDLE, *mut FILETIME, *mut FILETIME, *mut FILETIME, *mut FILETIME) -> i32;

/// The processor time of all threads since the start
pub fn processor_time() -> Duration {
    // SAFETY: it takes nothing, and the result is always valid
    used(GetProcessTimes, unsafe { GetCurrentProcess() })
}

/// The processor time of this thread, in steps of about 16 ms
pub fn thread_time() -> Duration {
    // SAFETY: it takes nothing, and the result is always valid
    used(GetThreadTimes, unsafe { GetCurrentThread() })
}

fn used(times: Times, of: HANDLE) -> Duration {
    let [mut start, mut end, mut system, mut user] = [FILETIME::default(); 4];
    // SAFETY: both functions only write to these four. If one fails they stay zero
    unsafe { times(of, &mut start, &mut end, &mut system, &mut user) };
    // In steps of 100 ns
    let duration = |time: FILETIME| {
        Duration::from_nanos((u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime)) * 100)
    };
    duration(system) + duration(user)
}

/// Lets everything that waits wake up within about a millisecond, until the process ends. Otherwise Windows only looks
/// every 15.6 ms, which is more than there is between two looks at the connections of the players.
pub fn use_precise_timers() {
    // SAFETY: it takes a number. If the system can't do it, everything goes on with what it can
    unsafe { timeBeginPeriod(1) };
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    #[test]
    fn measures_itself() {
        let before = memory().unwrap();
        let start = Instant::now();
        let used = vec![1_u8; 64 * 1024 * 1024];
        while start.elapsed() < Duration::from_millis(100) {
            std::hint::black_box(&used);
        }
        let after = memory().unwrap();
        assert!(after.resident > before.resident + 32 * 1024 * 1024, "{before:?} {after:?}");
        assert!(after.peak >= after.resident);
        assert!(thread_time() > Duration::from_millis(20) && processor_time() >= thread_time());
    }

    #[test]
    fn short_waits_are_short() {
        use_precise_timers();
        let start = Instant::now();
        // Not `sleep`, which has a precise timer of its own
        let (_sender, nothing) = std::sync::mpsc::channel::<()>();
        assert!((0..50).all(|_| nothing.recv_timeout(Duration::from_millis(1)).is_err()));
        assert!(start.elapsed() < Duration::from_millis(400), "{:?}", start.elapsed());
    }
}
