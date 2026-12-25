//! The allocator of the binary, which also records the heap profiles
//!
//! No Java counterpart: the JVM brings its own memory management.

#[global_allocator]
static ALLOCATOR: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

/// jemalloc reads its options from this symbol when the process starts.
///
/// It gives freed memory back after one second instead of ten, and it remembers the stack of one
/// allocation for about every 512 KiB. That is cheap enough to leave on, and only so does a heap
/// profile know what was allocated before someone asked for it.
#[cfg(not(target_os = "linux"))]
#[export_name = "_rjem_malloc_conf"]
pub static OPTIONS: &[u8] =
    b"prof:true,prof_active:true,lg_prof_sample:19,dirty_decay_ms:1000,muzzy_decay_ms:0\0";

/// On Linux jemalloc can also do it in a thread of its own. Without it, the memory of players who left
/// stays until somebody allocates again, which was 90 MiB after ten of them.
#[cfg(target_os = "linux")]
#[export_name = "_rjem_malloc_conf"]
pub static OPTIONS: &[u8] =
    b"prof:true,prof_active:true,lg_prof_sample:19,dirty_decay_ms:1000,muzzy_decay_ms:0,background_thread:true\0";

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

#[cfg(test)]
mod tests {
    use super::*;
    use geyserite_core::statistics::ProcessStatistics;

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
