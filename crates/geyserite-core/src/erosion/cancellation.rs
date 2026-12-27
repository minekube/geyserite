//! What waits for an answer of the Erosion plugin can be cancelled
//!
//! In Java the game thread waits, while the network thread receives the answer. Here the task of
//! the session waits, and the one that reads what the server sends receives the answer.
//!
//! Ported from: org/geysermc/geyser/erosion/ErosionCancellationException.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/erosion/ErosionCancellationException.java

use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};

use tokio::runtime::{Handle, RuntimeFlavor};

use crate::session::GeyserSession;

/// Unwinds the stack if a lookup is cancelled, like the exception of Java. It is no panic: nothing
/// is printed, and [`run`] or the translation of a packet catch it.
pub struct ErosionCancellation;

pub(super) fn cancel() -> ! {
    resume_unwind(Box::new(ErosionCancellation))
}

/// Runs something that may look up blocks. If that is cancelled, the rest of the task is skipped.
///
/// Ported from: `GeyserSession.executeRunnable`
pub fn run(session: &GeyserSession, task: impl FnOnce()) {
    let task = || catch_unwind(AssertUnwindSafe(task));
    let result = if session.erosion().is_active() { off_workers(task) } else { task() };
    if let Err(payload) = result {
        if payload.is::<ErosionCancellation>() {
            tracing::debug!("Caught ErosionCancellation");
        } else {
            resume_unwind(payload);
        }
    }
}

/// Tells the runtime that the thread may wait: for an answer, for a lock of someone who waits for
/// one, or for a disk. Otherwise there may be no thread left to receive the answer, and the other
/// players of the thread would wait as well.
pub(crate) fn off_workers<T>(task: impl FnOnce() -> T) -> T {
    let has_other_threads =
        Handle::try_current().is_ok_and(|runtime| runtime.runtime_flavor() == RuntimeFlavor::MultiThread);
    if has_other_threads {
        tokio::task::block_in_place(task)
    } else {
        task()
    }
}
