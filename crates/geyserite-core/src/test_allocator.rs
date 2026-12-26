//! Counts what a test allocates in its own thread

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct CountingAllocator;

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

thread_local! {
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
    /// Negative if the thread freed what others allocated
    static BYTES: Cell<isize> = const { Cell::new(0) };
    static MOST_BYTES: Cell<isize> = const { Cell::new(0) };
}

// SAFETY: everything is left to the allocator of the system
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ALLOCATIONS.try_with(|allocations| allocations.set(allocations.get() + 1));
        let bytes = add(layout.size() as isize);
        let _ = MOST_BYTES.try_with(|most| most.set(most.get().max(bytes)));
        // SAFETY: the caller promised what the allocator of the system wants
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        add(-(layout.size() as isize));
        // SAFETY: the caller promised what the allocator of the system wants
        unsafe { System.dealloc(pointer, layout) }
    }
}

fn add(bytes: isize) -> isize {
    let sum = BYTES.try_with(|sum| {
        sum.set(sum.get() + bytes);
        sum.get()
    });
    sum.unwrap_or_default()
}

/// How often the code allocates
pub fn allocations(code: impl FnOnce()) -> usize {
    let before = ALLOCATIONS.get();
    code();
    ALLOCATIONS.get() - before
}

/// How many bytes the code has at once at most
pub fn peak(code: impl FnOnce()) -> isize {
    let before = BYTES.get();
    MOST_BYTES.set(before);
    code();
    MOST_BYTES.get() - before
}

/// How many bytes are still in use after the code
pub fn kept(code: impl FnOnce()) -> usize {
    usize::try_from(difference(code)).expect("nothing from before is freed")
}

/// The same for code that adds something to a table that all tests share. That can grow or shrink
/// meanwhile, because of what the others have in it. So this measures five times, and gives the one in
/// the middle. After `undo` everything has to be as before.
pub fn usually_kept(code: impl Fn(), undo: impl Fn()) -> usize {
    let mut times: [isize; 5] = std::array::from_fn(|_| {
        let bytes = difference(&code);
        undo();
        bytes
    });
    times.sort_unstable();
    usize::try_from(times[2]).expect("nothing from before is freed")
}

fn difference(code: impl FnOnce()) -> isize {
    let before = BYTES.get();
    code();
    BYTES.get() - before
}

/// What this thread allocated and didn't free, for code that has to wait in between
pub fn heap_bytes() -> isize {
    BYTES.get()
}

/// Runs a test again in a process of its own, for one that measures a table that all tests share. It grows and
/// shrinks with what the others have in it, and whoever does that counts the bytes. Also for one that needs the
/// store of bytes without the file that others open. True in that process, and everywhere else the test is over.
#[track_caller]
pub fn is_alone(test: &str) -> bool {
    const VARIABLE: &str = "GEYSERITE_TEST_ALONE";
    if std::env::var_os(VARIABLE).is_some_and(|name| name == test) {
        return true;
    }
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([test, "--exact", "--nocapture"])
        .env(VARIABLE, test)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout) + String::from_utf8_lossy(&output.stderr);
    println!("{text}");
    assert!(output.status.success() && text.contains("1 passed"), "{test} fails on its own");
    false
}
