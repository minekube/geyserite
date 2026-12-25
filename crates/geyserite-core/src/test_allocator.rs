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

/// How many bytes are left of the code, with what it returns
pub fn kept<T>(code: impl FnOnce() -> T) -> (T, isize) {
    let before = BYTES.get();
    let result = code();
    (result, BYTES.get() - before)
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
    let before = BYTES.get();
    code();
    usize::try_from(BYTES.get() - before).expect("nothing from before is freed")
}
