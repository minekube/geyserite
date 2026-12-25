//! What the process uses, with the allocator of the standalone version

use std::alloc::{GlobalAlloc, Layout};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use geyserite_core::statistics::ProcessStatistics;

static ALLOCATOR: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

/// The same options as in the standalone version, but without its profiles
#[export_name = "_rjem_malloc_conf"]
pub static OPTIONS: &[u8] = b"dirty_decay_ms:1000,muzzy_decay_ms:0\0";

static LIVE: AtomicUsize = AtomicUsize::new(0);
static LIVE_ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);

pub struct CountingAllocator;

// SAFETY: everything is done by the real allocator
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LIVE_ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        count(0, layout.size());
        ALLOCATOR.alloc(layout)
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        LIVE_ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        count(0, layout.size());
        ALLOCATOR.alloc_zeroed(layout)
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        LIVE_ALLOCATIONS.fetch_sub(1, Ordering::Relaxed);
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        ALLOCATOR.dealloc(pointer, layout);
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count(layout.size(), new_size);
        ALLOCATOR.realloc(pointer, layout, new_size)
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
    pub live_allocations: usize,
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
    Usage {
        live: LIVE.load(Ordering::Relaxed),
        live_allocations: LIVE_ALLOCATIONS.load(Ordering::Relaxed),
        allocations: ALLOCATIONS.load(Ordering::Relaxed),
        resident: ProcessStatistics::now().resident_bytes.unwrap_or_default() as usize,
        cpu: time(usage.ru_utime) + time(usage.ru_stime),
    }
}
