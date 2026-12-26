//! Work with files and images, which can take a while and would hold up the players in the same thread
//!
//! No Java counterpart: there the downloads of `SkinProvider`, `AssetUtils` and `ResourcePackLoader` have threads
//! of their own.

use tokio::sync::Semaphore;
use tokio::task::{spawn_blocking, JoinError};

/// How much is done at once, as every thread and every image needs memory. Java has 14 threads for skins alone,
/// but they wait for the downloads as well.
static THREADS: Semaphore = Semaphore::const_new(4);

/// Does something in a thread for that. If it panics, that is only an error, as images come from strangers.
pub(crate) async fn in_background<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, JoinError> {
    let thread = THREADS.acquire().await.expect("it is never closed");
    spawn_blocking(move || {
        // Until it is done, even if nobody waits for it anymore
        let _thread = thread;
        work()
    })
    .await
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    use super::*;

    #[tokio::test]
    async fn it_holds_up_nobody_and_a_panic_is_only_an_error() {
        // There is only one thread, so this would wait forever in there
        let (go_on, blocked) = std::sync::mpsc::channel();
        let slow = in_background(move || blocked.recv_timeout(Duration::from_secs(10)).is_ok());
        let other = async { go_on.send(()).unwrap() };
        assert!(tokio::join!(slow, other).0.unwrap());

        assert!(in_background(|| panic!("this is meant to happen")).await.is_err());
        assert_eq!(in_background(|| 5).await.unwrap(), 5);
    }

    #[tokio::test]
    async fn only_a_few_threads_work_at_once() {
        let (working, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let tasks = (0..40).map(|_| {
            let (working, most) = (working.clone(), most.clone());
            in_background(move || {
                most.fetch_max(working.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(5));
                working.fetch_sub(1, Ordering::SeqCst);
            })
        });
        for done in futures::future::join_all(tasks).await {
            done.unwrap();
        }
        assert!(most.load(Ordering::SeqCst) <= 4);
    }
}
