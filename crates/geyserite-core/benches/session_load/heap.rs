//! What the process uses, with the allocator of the standalone version

use std::alloc::{GlobalAlloc, Layout};
use std::backtrace::Backtrace;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use geyserite_core::statistics::ProcessStatistics;

static ALLOCATOR: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

/// The same options as in the standalone version, but without its profiles
#[export_name = "_rjem_malloc_conf"]
pub static OPTIONS: &[u8] = b"dirty_decay_ms:1000,muzzy_decay_ms:0\0";

/// Threads count apart from each other. Otherwise they would wait for the memory of the numbers, and
/// that took a third of the processor time.
#[repr(align(128))]
struct Counters {
    /// Below zero if others allocated what the thread frees
    live: AtomicIsize,
    live_allocations: AtomicIsize,
    allocations: AtomicU64,
}

static COUNTERS: [Counters; 64] = [const {
    Counters { live: AtomicIsize::new(0), live_allocations: AtomicIsize::new(0), allocations: AtomicU64::new(0) }
}; 64];

fn counters() -> &'static Counters {
    static THREADS: AtomicUsize = AtomicUsize::new(0);
    thread_local!(static INDEX: Cell<usize> = const { Cell::new(usize::MAX) });
    let index = INDEX.get();
    if index != usize::MAX {
        return &COUNTERS[index];
    }
    INDEX.set(THREADS.fetch_add(1, Ordering::Relaxed) % COUNTERS.len());
    counters()
}

/// Whether one of [`SAMPLE`] allocations is remembered with its call stack
pub static WATCHED: AtomicBool = AtomicBool::new(false);
const SAMPLE: u64 = 97;
static STACKS: Mutex<Vec<Backtrace>> = Mutex::new(Vec::new());

pub struct CountingAllocator;

// SAFETY: everything is done by the real allocator
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        counters().live_allocations.fetch_add(1, Ordering::Relaxed);
        count(0, layout.size());
        ALLOCATOR.alloc(layout)
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        counters().live_allocations.fetch_add(1, Ordering::Relaxed);
        count(0, layout.size());
        ALLOCATOR.alloc_zeroed(layout)
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        counters().live_allocations.fetch_sub(1, Ordering::Relaxed);
        counters().live.fetch_sub(layout.size() as isize, Ordering::Relaxed);
        ALLOCATOR.dealloc(pointer, layout);
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count(layout.size(), new_size);
        ALLOCATOR.realloc(pointer, layout, new_size)
    }
}

fn count(old_size: usize, new_size: usize) {
    let counters = counters();
    counters.live.fetch_add(new_size as isize - old_size as isize, Ordering::Relaxed);
    let index = counters.allocations.fetch_add(1, Ordering::Relaxed);
    if index % SAMPLE == 0 && WATCHED.load(Ordering::Relaxed) {
        remember_stack();
    }
}

fn remember_stack() {
    // Allocates as well
    thread_local!(static BUSY: Cell<bool> = const { Cell::new(false) });
    if BUSY.try_with(|busy| busy.replace(true)).unwrap_or(true) {
        return;
    }
    STACKS.lock().unwrap().push(Backtrace::force_capture());
    BUSY.set(false);
}

/// The functions of Geyserite that allocated most often while it was [`WATCHED`]
pub fn print_allocating_functions() {
    let stacks = std::mem::take(&mut *STACKS.lock().unwrap());
    let mut counts = HashMap::<String, usize>::new();
    for stack in &stacks {
        let stack = stack.to_string();
        let ours = stack
            .lines()
            .filter_map(|line| line.split_once(": ").map(|(_, function)| function.trim_start_matches('<')))
            .filter(|function| ["geyserite", "bedrock_protocol", "rak_rs"].iter().any(|it| function.starts_with(it)));
        *counts.entry(ours.take(3).collect::<Vec<_>>().join("\n        ")).or_default() += 1;
    }
    let mut counts: Vec<_> = counts.into_iter().collect();
    counts.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    for (functions, count) in counts.iter().take(40) {
        println!("{:>5.1} % {functions}", *count as f64 * 100.0 / stacks.len() as f64);
    }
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
    let sum = |number: fn(&Counters) -> isize| COUNTERS.iter().map(number).sum::<isize>();
    let time = |it: libc::timeval| Duration::new(it.tv_sec as u64, it.tv_usec as u32 * 1000);
    Usage {
        live: sum(|it| it.live.load(Ordering::Relaxed)) as usize,
        live_allocations: sum(|it| it.live_allocations.load(Ordering::Relaxed)) as usize,
        allocations: COUNTERS.iter().map(|it| it.allocations.load(Ordering::Relaxed)).sum(),
        resident: ProcessStatistics::now().resident_bytes.unwrap_or_default() as usize,
        cpu: time(usage.ru_utime) + time(usage.ru_stime),
    }
}

/// The processor time of this thread, which other programs hardly change
pub fn thread_time() -> Duration {
    // SAFETY: a zeroed timespec is valid, and the system only writes to it
    let time = unsafe {
        let mut time: libc::timespec = std::mem::zeroed();
        libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut time);
        time
    };
    Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
}
