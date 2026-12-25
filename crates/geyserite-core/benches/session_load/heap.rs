//! What the process uses, however the allocator keeps it

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);

pub struct CountingAllocator;

// SAFETY: everything is done by the system's allocator
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(0, layout.size());
        System.alloc(layout)
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count(0, layout.size());
        System.alloc_zeroed(layout)
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        System.dealloc(pointer, layout);
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count(layout.size(), new_size);
        System.realloc(pointer, layout, new_size)
    }
}

fn count(old_size: usize, new_size: usize) {
    LIVE.fetch_add(new_size, Ordering::Relaxed);
    LIVE.fetch_sub(old_size, Ordering::Relaxed);
    ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
}

pub struct Usage {
    /// The bytes that are allocated
    pub live: usize,
    /// How often something was allocated so far
    pub allocations: u64,
    /// The memory of the process
    pub resident: usize,
    /// The processor time of all threads
    pub cpu: Duration,
}

pub fn usage() -> Usage {
    // SAFETY: a zeroed rusage is valid, and getrusage only writes to it
    let usage = unsafe {
        let mut usage: libc::rusage = std::mem::zeroed();
        libc::getrusage(libc::RUSAGE_SELF, &mut usage);
        usage
    };
    let time = |it: libc::timeval| Duration::new(it.tv_sec as u64, it.tv_usec as u32 * 1000);
    let process = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .expect("ps");
    let kibibytes: usize = String::from_utf8_lossy(&process.stdout).trim().parse().expect("a number");
    Usage {
        live: LIVE.load(Ordering::Relaxed),
        allocations: ALLOCATIONS.load(Ordering::Relaxed),
        resident: kibibytes * 1024,
        cpu: time(usage.ru_utime) + time(usage.ru_stime),
    }
}
