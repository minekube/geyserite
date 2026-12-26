//! Finds out where a signal interrupted a thread, on macOS and Linux
//!
//! All of this runs in a signal handler, so it may not allocate or wait.
//!
//! No Java counterpart: the JVM has tools of its own for this, like Flight Recorder.

use libc::ucontext_t;

/// It is not safe to look for callers while one of these libraries runs, as they can hold a lock
/// that is needed for it. macOS needs none.
pub const NO_CALLERS: &[&str] =
    if cfg!(target_os = "linux") { &["libc", "libgcc", "pthread", "vdso"] } else { &[] };

/// The instruction that was interrupted
///
/// # Safety
/// The context has to be the one that the signal handler got
pub unsafe fn interrupted(context: *const ucontext_t) -> usize {
    #[cfg(target_os = "macos")]
    // SAFETY: the one of a signal handler is complete
    let state = unsafe { &(*(*context).uc_mcontext).__ss };
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    return state.__pc as usize;
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    return state.__rip as usize;

    #[cfg(target_os = "linux")]
    // SAFETY: the one of a signal handler is complete
    let state = unsafe { &(*context).uc_mcontext };
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    return state.pc as usize;
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    return state.gregs[libc::REG_RIP as usize] as usize;
}

/// Passes on the addresses that the callers go on at, until there are no more or it gets `false`
///
/// The system can't be asked: macOS leaves out the interrupted function, and sometimes its caller.
/// But all code has to keep the frame pointer there. It points to the one of the caller, which is
/// followed by the return address.
///
/// # Safety
/// The context has to be the one that the signal handler got
#[cfg(target_os = "macos")]
pub unsafe fn callers(context: *const ucontext_t, mut next: impl FnMut(usize) -> bool) {
    // SAFETY: the one of a signal handler is complete
    let state = unsafe { &(*(*context).uc_mcontext).__ss };
    #[cfg(target_arch = "aarch64")]
    let (mut frame, stack_pointer) = (state.__fp as usize, state.__sp as usize);
    #[cfg(target_arch = "x86_64")]
    let (mut frame, stack_pointer) = (state.__rbp as usize, state.__rsp as usize);

    // Only the link register knows who called a function without a stack frame
    #[cfg(target_arch = "aarch64")]
    if !next(state.__lr as usize) {
        return;
    }
    let mut lowest = stack_pointer;
    // SAFETY: the thread that runs has a stack
    let highest = unsafe { libc::pthread_get_stackaddr_np(libc::pthread_self()) } as usize;
    while frame >= lowest && frame + 16 <= highest && frame % 8 == 0 {
        // SAFETY: it is aligned, and within the part of the stack that is used
        let [caller, return_address] = unsafe { *(frame as *const [usize; 2]) };
        if return_address == 0 || !next(return_address) {
            return;
        }
        lowest = frame + 16;
        frame = caller;
    }
}

/// Passes on the addresses that the callers go on at, until there are no more or it gets `false`
///
/// # Safety
/// The context has to be the one that the signal handler got
#[cfg(target_os = "linux")]
pub unsafe fn callers(context: *const ucontext_t, mut next: impl FnMut(usize) -> bool) {
    // SAFETY: the caller promises the same
    let address = unsafe { interrupted(context) };
    let mut found = false;
    let next = |frame: &backtrace::Frame| {
        // First come the functions of the signal handler
        let handler = !found;
        found |= frame.ip() as usize == address;
        handler || next(frame.ip() as usize)
    };
    // SAFETY: only finding names needs the lock that `trace` has in contrast to this
    unsafe { backtrace::trace_unsynchronized(next) };
}
