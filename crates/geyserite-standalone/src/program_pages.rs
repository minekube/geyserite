//! Gives back the memory that holds parts of the program itself
//!
//! Linux counts the pages of the binary that were read as memory of the process. Most of them are only
//! needed for a moment: the code that starts Geyserite, the mappings, and what a player needs to join.
//!
//! No Java counterpart: the JVM does that on its own.

use std::ffi::{c_int, c_void};
use std::time::Duration;

/// Only what was used in the last minute stays in memory. It never ends.
pub async fn release_every_minute() {
    let mut minutes = tokio::time::interval(Duration::from_secs(60));
    loop {
        minutes.tick().await;
        release();
    }
}

/// Takes the pages of the binary out of the memory of the process. What is still needed comes back once
/// somebody reads it, usually without the disk, as the system keeps files for as long as it has room.
fn release() {
    // SAFETY: the function fits what is asked for, and doesn't use the data
    unsafe { libc::dl_iterate_phdr(Some(release_program), std::ptr::null_mut()) };
}

/// Is called for the program first, and ends the search with that. The libraries are small.
unsafe extern "C" fn release_program(program: *mut libc::dl_phdr_info, _size: usize, _data: *mut c_void) -> c_int {
    const LAST: c_int = 1;
    // SAFETY: the loader gives us the segments of the program, which stay as long as it runs
    let (program, segments) = unsafe {
        let program = &*program;
        (program, std::slice::from_raw_parts(program.dlpi_phdr, program.dlpi_phnum.into()))
    };
    // SAFETY: only asks for a number
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as usize;
    // Those that can be written have the filled in addresses, which are not in the file
    for segment in segments.iter().filter(|it| it.p_type == libc::PT_LOAD && it.p_flags & libc::PF_W == 0) {
        let start = (program.dlpi_addr + segment.p_vaddr) as usize;
        let end = (start + segment.p_filesz as usize) / page * page;
        let start = start.next_multiple_of(page);
        // SAFETY: nobody can have written there, so reading it again from the file gives the same
        let result = unsafe { libc::madvise(start as *mut c_void, end.saturating_sub(start), libc::MADV_DONTNEED) };
        if result != 0 {
            tracing::debug!("Could not give back pages of the program: {}", std::io::Error::last_os_error());
        }
    }
    LAST
}

#[cfg(test)]
mod tests {
    #[test]
    fn pages_of_the_program_are_given_back_and_can_still_be_read() {
        // The third number are the pages in memory that come from files
        let from_files = || {
            let sizes = std::fs::read_to_string("/proc/self/statm").unwrap();
            sizes.split(' ').nth(2).unwrap().parse::<usize>().unwrap()
        };
        let read_pack = || geyserite_core::resources::read("GeyserIntegratedPack.mcpack").unwrap().iter().map(|byte| u64::from(*byte)).sum::<u64>();

        let content = read_pack();
        let before = from_files();
        super::release();
        // Other tests bring some back in the meantime
        assert!(from_files() < before);
        assert_eq!(read_pack(), content);
    }
}
