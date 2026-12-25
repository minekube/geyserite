//! What the process uses, with the allocator of the standalone version

use std::alloc::{GlobalAlloc, Layout};
use std::backtrace::Backtrace;
use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::c_void;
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


/// Whether allocations are remembered until they are freed, one of every [`OWNER_SAMPLE`] bytes
pub static OWNERS: AtomicBool = AtomicBool::new(false);
const OWNER_SAMPLE: usize = 2048;

/// The bytes that a sampled allocation stands for, and its call stack
type Sample = (usize, Box<[*mut c_void]>);

struct Samples(HashMap<usize, Sample>);

// SAFETY: the pointers are addresses of code, which nobody reads
unsafe impl Send for Samples {}

static LIVE: Mutex<Option<Samples>> = Mutex::new(None);

pub struct CountingAllocator;

// SAFETY: everything is done by the real allocator
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        counters().live_allocations.fetch_add(1, Ordering::Relaxed);
        count(0, layout.size());
        let pointer = ALLOCATOR.alloc(layout);
        remember_owner(pointer, layout.size());
        pointer
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        counters().live_allocations.fetch_add(1, Ordering::Relaxed);
        count(0, layout.size());
        let pointer = ALLOCATOR.alloc_zeroed(layout);
        remember_owner(pointer, layout.size());
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        counters().live_allocations.fetch_sub(1, Ordering::Relaxed);
        counters().live.fetch_sub(layout.size() as isize, Ordering::Relaxed);
        forget_owner(pointer);
        ALLOCATOR.dealloc(pointer, layout);
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count(layout.size(), new_size);
        forget_owner(pointer);
        let pointer = ALLOCATOR.realloc(pointer, layout, new_size);
        remember_owner(pointer, new_size);
        pointer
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


/// Does nothing for what it allocates itself
fn once(action: impl FnOnce()) {
    thread_local!(static BUSY: Cell<bool> = const { Cell::new(false) });
    if !BUSY.try_with(|busy| busy.replace(true)).unwrap_or(true) {
        action();
        BUSY.set(false);
    }
}

fn remember_stack() {
    once(|| STACKS.lock().unwrap().push(Backtrace::force_capture()));
}

fn remember_owner(pointer: *mut u8, size: usize) {
    if !OWNERS.load(Ordering::Relaxed) {
        return;
    }
    once(|| {
        thread_local!(static SKIPPED: Cell<usize> = const { Cell::new(0) });
        let bytes = SKIPPED.get() + size;
        SKIPPED.set(bytes % OWNER_SAMPLE);
        if bytes < OWNER_SAMPLE {
            return;
        }
        let mut stack = Vec::new();
        backtrace::trace(|frame| {
            stack.push(frame.ip());
            true
        });
        let sample = (bytes - bytes % OWNER_SAMPLE, stack.into());
        LIVE.lock().unwrap().get_or_insert_with(|| Samples(HashMap::new())).0.insert(pointer as usize, sample);
    });
}

fn forget_owner(pointer: *mut u8) {
    if OWNERS.load(Ordering::Relaxed) {
        once(|| _ = LIVE.lock().unwrap().as_mut().map(|samples| samples.0.remove(&(pointer as usize))));
    }
}

/// The functions of Geyserite whose allocations are still there, since [`OWNERS`] was set
pub fn print_owners(sessions: usize) {
    OWNERS.store(false, Ordering::SeqCst);
    let samples = LIVE.lock().unwrap().take().map(|samples| samples.0).unwrap_or_default();
    let mut names = HashMap::<*mut c_void, Vec<String>>::new();
    let mut sizes = HashMap::<String, usize>::new();
    for (size, stack) in samples.into_values() {
        let mut ours = Vec::new();
        for address in stack {
            let functions = names.entry(address).or_insert_with(|| {
                let mut names = Vec::new();
                backtrace::resolve(address, |symbol| {
                    names.extend(symbol.name().map(|name| format!("{name:#} {}", symbol.lineno().unwrap_or(0))));
                });
                names
            });
            let is_ours = |name: &&String| {
                let name = name.trim_start_matches('<');
                ["geyserite", "bedrock_protocol", "rak_rs", "session_load::"].iter().any(|it| name.starts_with(it))
                    && !name.contains("session_load::heap")
            };
            ours.extend(functions.iter().filter(is_ours).cloned());
        }
        ours.truncate(5);
        *sizes.entry(ours.join("\n             ")).or_default() += size;
    }
    let mut sizes: Vec<_> = sizes.into_iter().collect();
    sizes.sort_by_key(|(_, size)| std::cmp::Reverse(*size));
    for (functions, size) in sizes.iter().take(60) {
        println!("{:>8.1} KiB {functions}", *size as f64 / 1024.0 / sessions as f64);
    }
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
