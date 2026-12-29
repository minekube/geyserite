//! The allocator of the binary, which also records the heap profiles
//!
//! No Java counterpart: the JVM brings its own memory management.

#[global_allocator]
static ALLOCATOR: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

/// jemalloc reads its options from this symbol when the process starts.
///
/// - It gives freed memory back after a tenth of a second instead of ten.
/// - It would make four arenas for each processor of the machine, no matter how many a container may use. Each
///   of them keeps half empty pages for itself, and two are enough for us.
/// - The caches of the threads only take what has up to 4 KiB instead of 32.
/// - It remembers the stack of one allocation for about every 512 KiB. That is cheap enough to leave on, and
///   only so does a heap profile know what was allocated before someone asked for it.
///
/// The size of its pages matters even more, but is a setting of the build, see `.cargo/config.toml`.
#[cfg(not(target_os = "linux"))]
#[unsafe(export_name = "_rjem_malloc_conf")]
pub static OPTIONS: &[u8] =
    b"prof:true,prof_active:true,lg_prof_sample:19,narenas:2,tcache_max:4096,dirty_decay_ms:100,muzzy_decay_ms:0\0";

/// On Linux jemalloc can also do it in a thread of its own. Without it, the memory of players who left
/// stays until somebody allocates again, which was 90 MiB after ten of them.
///
/// And it asks for small pages only. Where the system joins them to larger ones by itself, a part that is given
/// back is still counted for the container until the whole page is free. With pages of 16 KiB that was 25 MB for
/// 100 players, which the statistics of the process don't show.
#[cfg(target_os = "linux")]
// Jemalloc looks for this name, and reads up to the zero at the end
#[unsafe(export_name = "_rjem_malloc_conf")]
pub static OPTIONS: &[u8] =
    b"prof:true,prof_active:true,lg_prof_sample:19,narenas:2,tcache_max:4096,dirty_decay_ms:100,muzzy_decay_ms:0,background_thread:true,thp:never\0";

/// Gives all freed memory back to the system right away.
///
/// Where jemalloc has no thread for it, it only does it on its own while something is allocated. Without
/// players that doesn't happen, and it would keep what was needed to read the mappings.
pub fn release_freed_memory() {
    // `MALLCTL_ARENAS_ALL` of jemalloc
    const PURGE_ALL_ARENAS: &std::ffi::CStr = c"arena.4096.purge";
    let (none, no_length) = (std::ptr::null_mut(), std::ptr::null_mut());
    // SAFETY: the name is a C string, and purging neither reads nor writes a value
    let error = unsafe { tikv_jemalloc_sys::mallctl(PURGE_ALL_ARENAS.as_ptr(), none, no_length, none, 0) };
    if error != 0 {
        tracing::debug!("jemalloc could not release memory: error {error}");
    }
}

/// Records the stacks for the heap profiles without the search that each of them would end with on Alpine.
///
/// Threads begin in a function of musl there, for which the program has no information how to unwind it. Before the
/// unwinder accepts that, it goes through what there is about all functions, 2 MB. That was a quarter of the
/// processor time with 50 players. So this remembers what was outermost once, and ends there the next time.
#[cfg(any(test, target_env = "musl"))]
pub mod stacks {
    use std::ffi::{c_int, c_uint, c_void};
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    /// `_URC_NO_REASON` and `_URC_END_OF_STACK`
    const CONTINUE: c_int = 0;
    const END: c_int = 5;

    /// The functions that threads begin with, as far as the unwinder sees. There is one for the main thread, one for
    /// those of Rust and one for that of jemalloc. Without room for another one, its stacks only take longer.
    static OUTERMOST: [AtomicUsize; 8] = [const { AtomicUsize::new(0) }; 8];

    unsafe extern "C" {
        fn _Unwind_Backtrace(each: extern "C" fn(*mut c_void, *mut c_void) -> c_int, walk: *mut c_void) -> c_int;
        fn _Unwind_GetIP(context: *mut c_void) -> usize;
        fn _Unwind_GetRegionStart(context: *mut c_void) -> usize;
    }

    struct Walk<'a> {
        stack: &'a mut [*mut c_void],
        length: usize,
        /// Where the last function starts
        function: usize,
        is_done: bool,
    }

    /// Makes jemalloc use this. Before, it asks the unwinder itself.
    pub fn use_for_heap_profiles() {
        let mut hook: unsafe extern "C" fn(*mut *mut c_void, *mut c_uint, c_uint) = record;
        let (none, no_length) = (std::ptr::null_mut(), std::ptr::null_mut());
        // SAFETY: the name is a C string, and the value has the type that belongs to it
        let error = unsafe {
            tikv_jemalloc_sys::mallctl(
                c"experimental.hooks.prof_backtrace".as_ptr(),
                none,
                no_length,
                (&raw mut hook).cast(),
                size_of_val(&hook),
            )
        };
        // There is no log yet, and nothing is wrong with the profiles
        debug_assert_eq!(error, 0);
    }

    /// Runs while something is allocated, so it may not do that itself
    unsafe extern "C" fn record(stack: *mut *mut c_void, length: *mut c_uint, maximum: c_uint) {
        // SAFETY: jemalloc has as much room as it says
        let stack = unsafe { std::slice::from_raw_parts_mut(stack, maximum as usize) };
        let recorded = walk(stack);
        // SAFETY: jemalloc wants to know it
        unsafe { *length = recorded as c_uint };
    }

    /// Returns how many addresses it has found
    pub(super) fn walk(stack: &mut [*mut c_void]) -> usize {
        let mut walk = Walk { stack, length: 0, function: 0, is_done: false };
        // SAFETY: `each` gets what it expects, and only until this returns
        unsafe { _Unwind_Backtrace(each, (&raw mut walk).cast()) };
        if !walk.is_done && walk.function != 0 {
            remember(walk.function);
        }
        walk.length
    }

    extern "C" fn each(context: *mut c_void, walk: *mut c_void) -> c_int {
        // SAFETY: it is the one from above, and nobody else has it
        let walk = unsafe { &mut *walk.cast::<Walk>() };
        // SAFETY: the context is valid until this returns
        let (address, function) = unsafe { (_Unwind_GetIP(context), _Unwind_GetRegionStart(context)) };
        if address == 0 {
            return END;
        }
        let Some(next) = walk.stack.get_mut(walk.length) else {
            walk.is_done = true;
            return END;
        };
        *next = address as *mut c_void;
        walk.length += 1;
        walk.function = function;
        walk.is_done = function != 0 && OUTERMOST.iter().any(|it| it.load(Relaxed) == function);
        if walk.is_done {
            END
        } else {
            CONTINUE
        }
    }

    fn remember(function: usize) {
        for place in &OUTERMOST {
            match place.compare_exchange(0, function, Relaxed, Relaxed) {
                Err(other) if other != function => {}
                _ => return,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geyserite_core::statistics::ProcessStatistics;

    /// It ignores options that it doesn't know, or can't read
    #[test]
    fn the_options_are_used() {
        let read = |name: &[u8]| {
            // SAFETY: all of them are numbers of this size
            unsafe { tikv_jemalloc_ctl::raw::read::<usize>(name) }.unwrap()
        };
        // SAFETY: as above
        let arenas = unsafe { tikv_jemalloc_ctl::raw::read::<u32>(b"opt.narenas\0") }.unwrap();
        assert_eq!(arenas, 2);
        assert_eq!(read(b"opt.tcache_max\0"), 4096);
        assert_eq!(read(b"opt.dirty_decay_ms\0"), 100);
        assert_eq!(read(b"opt.lg_prof_sample\0"), 19);
        #[cfg(target_os = "linux")]
        {
            // On ARM it only has these because the build asks for them
            assert_eq!(read(b"arenas.page\0"), 4096);
            // SAFETY: a text that is always there
            let huge_pages = unsafe { tikv_jemalloc_ctl::raw::read_str(b"opt.thp\0") }.unwrap();
            // The second one where the system has no huge pages at all
            assert!(huge_pages == c"never" || huge_pages == c"not supported", "{huge_pages:?}");
        }
    }

    #[test]
    fn stacks_are_complete_when_the_outermost_function_is_known() {
        stacks::use_for_heap_profiles();
        let last_of_all = || {
            let mut last = None;
            // With glibc there is a frame without an address after it
            backtrace::trace(|frame| {
                last = Some(frame.ip()).filter(|it| !it.is_null()).or(last);
                true
            });
            last
        };
        std::thread::spawn(move || {
            // The first one may have to find it
            for _ in 0..3 {
                let mut stack = [std::ptr::null_mut(); 128];
                let length = stacks::walk(&mut stack);
                assert_eq!(stack[..length].last().copied(), last_of_all());
            }
            // As much as there is room for
            assert_eq!(stacks::walk(&mut [std::ptr::null_mut(); 2]), 2);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn freed_memory_goes_back_to_the_system() {
        const SIZE: u64 = 128 * 1024 * 1024;
        let resident = || ProcessStatistics::now().resident_bytes.unwrap();
        let freed: Vec<_> = (0..SIZE / 4096).map(|_| std::hint::black_box(vec![1_u8; 4096])).collect();
        let used = resident();
        drop(freed);
        release_freed_memory();
        // Other tests allocate in the meantime
        assert!(resident() < used - SIZE / 2);
    }
}
