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
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        add(-(layout.size() as isize));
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

/// The same for code that returns something, which counts as well
pub fn returned_and_kept<T>(code: impl FnOnce() -> T) -> (T, usize) {
    let mut result = None;
    let bytes = kept(|| result = Some(code()));
    (result.expect("the code ran"), bytes)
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
