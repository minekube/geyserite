//! Everything that happens to a player happens one after the other
//!
//! Java has a thread for this, which some players share. Here it is a task for each of them. The
//! packets of both sides, the ticks and what is scheduled wait in the same queue for their turn.
//!
//! Ported from: org/geysermc/geyser/session/GeyserSession.java
//! Ported from: org/geysermc/geyser/registry/PacketTranslatorRegistry.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/GeyserSession.java

use std::any::Any;
use std::cell::Cell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock, Weak};
use std::time::{Duration, Instant};

use tokio::sync::{mpsc, oneshot};

use super::GeyserSession;
use crate::erosion::{self, ErosionCancellation};
use crate::network::unhandled_packets::log_failure;
use crate::privacy::runtime_detail;

type Task = Box<dyn FnOnce(&GeyserSession) + Send>;

/// How much may wait before the connections have to wait, too
const MAX_WAITING: usize = 1024;

/// How long a session may go on while others wait for the thread
const MAX_TURN: Duration = Duration::from_millis(1);

thread_local! {
    /// The session whose task runs in this thread
    static CURRENT: Cell<Option<u64>> = const { Cell::new(None) };
}

#[derive(Default)]
pub struct EventLoop {
    /// The session owns the only sender, so the loop ends with the session
    tasks: OnceLock<mpsc::UnboundedSender<Task>>,
    waiting: AtomicUsize,
}

/// The session whose task runs in this thread right now, see [`GeyserSession::session_id`]
pub(crate) fn current_session() -> Option<u64> {
    CURRENT.get()
}

impl GeyserSession {
    /// From now on what happens waits for its turn. Until then, as in most tests, it happens at
    /// once.
    pub fn start_event_loop(self: &Arc<Self>) {
        self.event_loop.tasks.get_or_init(|| {
            let (sender, tasks) = mpsc::unbounded_channel();
            tokio::spawn(run_tasks(Arc::downgrade(self), tasks));
            sender
        });
    }

    /// Runs something after everything that waits already. It may look up blocks: if that is
    /// cancelled, the rest of the task is skipped.
    ///
    /// Ported from: `GeyserSession.executeInEventLoop`
    pub fn execute_in_event_loop(&self, task: impl FnOnce(&GeyserSession) + Send + 'static) {
        match self.event_loop.tasks.get() {
            Some(tasks) => {
                self.event_loop.waiting.fetch_add(1, Ordering::Relaxed);
                // Fails only if the whole runtime ends
                let _ = tasks.send(Box::new(task));
            }
            None => erosion::run(self, || task(self)),
        }
    }

    /// Runs something at once if this is already the turn of a task of this session
    ///
    /// Ported from: `GeyserSession.ensureInEventLoop`
    pub fn ensure_in_event_loop(&self, task: impl FnOnce(&GeyserSession) + Send + 'static) {
        if self.is_in_event_loop() {
            erosion::run(self, || task(self));
        } else {
            self.execute_in_event_loop(task);
        }
    }

    /// Whether this is the turn of a task of this session
    pub(crate) fn is_in_event_loop(&self) -> bool {
        CURRENT.get() == Some(self.session_id())
    }

    /// Waits until everything is done that waits now
    pub async fn wait_for_event_loop(&self) {
        let (done, is_done) = oneshot::channel();
        self.execute_in_event_loop(move |_| _ = done.send(()));
        // An error means that there is no event loop anymore
        let _ = is_done.await;
    }

    /// Makes a connection wait that sends more than we can handle, or the queue would only grow.
    pub(crate) async fn wait_for_room(&self) {
        // With Erosion a task may wait for the next packet of the server
        if self.event_loop.waiting.load(Ordering::Relaxed) > MAX_WAITING && !self.erosion().is_active() {
            self.wait_for_event_loop().await;
        }
    }
}

async fn run_tasks(session: Weak<GeyserSession>, mut tasks: mpsc::UnboundedReceiver<Task>) {
    let mut turn_started = Instant::now();
    while let Some(task) = next_task(&mut tasks, &mut turn_started).await {
        let Some(session) = session.upgrade() else { return };
        session.event_loop.waiting.fetch_sub(1, Ordering::Relaxed);
        CURRENT.set(Some(session.session_id()));
        run_task(&session, task);
        // The handlers of extensions get what the task sent. If one is cancelled, the others follow.
        while session.network().has_packet_handlers() && session.network().has_outgoing() {
            run_task(&session, GeyserSession::hand_over_packets);
        }
        CURRENT.set(None);
    }
}

fn run_task(session: &GeyserSession, task: impl FnOnce(&GeyserSession)) {
    let Err(panic) = catch_unwind(AssertUnwindSafe(|| erosion::run(session, || task(session)))) else { return };
    tracing::error!(
        "Error thrown in session of {}: {}",
        runtime_detail(&session.bedrock_username()),
        runtime_detail(panic_message(&*panic))
    );
}

async fn next_task(tasks: &mut mpsc::UnboundedReceiver<Task>, turn_started: &mut Instant) -> Option<Task> {
    if turn_started.elapsed() > MAX_TURN {
        tokio::task::yield_now().await;
        *turn_started = Instant::now();
    }
    if let Ok(task) = tasks.try_recv() {
        return Some(task);
    }
    let task = tasks.recv().await;
    *turn_started = Instant::now();
    task
}

/// Runs what translates a packet. If that fails the packet is lost, but the game goes on.
///
/// Ported from: `PacketTranslatorRegistry.translate0`
pub(crate) fn translate(session: &GeyserSession, packet: &str, translator: impl FnOnce()) {
    if session.is_closed() {
        return;
    }
    let Err(panic) = catch_unwind(AssertUnwindSafe(translator)) else { return };
    if panic.is::<ErosionCancellation>() {
        tracing::debug!("Caught ErosionCancellation");
        return;
    }
    log_failure(session, packet, &runtime_detail(panic_message(&*panic)).to_string());
}

/// The text of a panic, for the log
pub(crate) fn panic_message(panic: &(dyn Any + Send)) -> &str {
    let text = panic.downcast_ref::<String>().map(String::as_str);
    text.or_else(|| panic.downcast_ref::<&str>().copied()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{channel, TryRecvError};

    use parking_lot::Mutex;

    use super::*;

    async fn session() -> Arc<GeyserSession> {
        let session = GeyserSession::shared_for_test().await;
        session.start_event_loop();
        session
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn both_sides_the_ticks_and_the_timers_take_turns() {
        let session = session().await;
        session.update_ticking_state(1000.0, false);
        let is_busy = Arc::new(Mutex::new(()));
        let done = Arc::new(Mutex::new(vec![]));
        let task = |sender: usize, index: usize| {
            let (is_busy, done) = (is_busy.clone(), done.clone());
            move |_: &GeyserSession| {
                let _busy = is_busy.try_lock().expect("two tasks at the same time");
                std::thread::sleep(Duration::from_micros(20));
                done.lock().push((sender, index));
            }
        };
        let senders: Vec<_> = (0..3)
            .map(|sender| {
                let session = session.clone();
                let tasks: Vec<_> = (0..200).map(|index| task(sender, index)).collect();
                tokio::spawn(async move {
                    for task in tasks {
                        if sender == 2 {
                            session.schedule_in_event_loop(Duration::ZERO, move |session| task(&session));
                        } else {
                            session.execute_in_event_loop(task);
                        }
                        tokio::task::yield_now().await;
                    }
                })
            })
            .collect();
        for sender in senders {
            sender.await.unwrap();
        }
        while done.lock().len() < 600 {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        let of = |sender| done.lock().iter().filter(|it| it.0 == sender).map(|it| it.1).collect::<Vec<_>>();
        assert_eq!(of(0), (0..200).collect::<Vec<_>>());
        assert_eq!(of(1), (0..200).collect::<Vec<_>>());
        assert!(session.ticks() > 0);
    }

    #[tokio::test]
    async fn a_task_that_fails_does_not_stop_the_others() {
        let session = session().await;
        session.execute_in_event_loop(|_| panic!("this is meant to happen"));
        session.execute_in_event_loop(|session| {
            translate(session, "BrokenPacket", || panic!("this too"));
            session.set_world_name("the next task".into());
        });
        session.wait_for_event_loop().await;
        assert_eq!(session.world_name(), "the next task");
    }

    #[tokio::test]
    async fn only_the_task_of_the_same_session_does_not_wait() {
        let (session, other) = (session().await, session().await);
        let order = Arc::new(Mutex::new(vec![]));
        let note = |text: &'static str| {
            let order = order.clone();
            move |_: &GeyserSession| order.lock().push(text)
        };
        let (inside, for_other, after) = (note("inside"), note("other"), note("after"));
        let other_session = other.clone();
        session.execute_in_event_loop(move |session| {
            session.ensure_in_event_loop(inside);
            other_session.ensure_in_event_loop(for_other);
            after(session);
        });
        session.ensure_in_event_loop(note("outside"));
        assert!(order.lock().is_empty());
        session.wait_for_event_loop().await;
        other.wait_for_event_loop().await;
        let order = order.lock();
        assert_eq!(order[..2], ["inside", "after"]);
        assert!(order.contains(&"outside") && order.contains(&"other"));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn ticks_do_not_pile_up() {
        let session = session().await;
        let start = Instant::now();
        let ticks = session.ticks();
        session.update_ticking_state(1000.0, false);
        let (go_on, blocked) = channel::<()>();
        session.execute_in_event_loop(move |_| _ = blocked.recv());
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(session.event_loop.waiting.load(Ordering::Relaxed) <= 1);

        // But the time that was lost is made up for, as in Java
        go_on.send(()).unwrap();
        for _ in 0..100 {
            if (session.ticks() - ticks) as u128 + 50 >= start.elapsed().as_millis() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("{} ticks in {:?}", session.ticks() - ticks, start.elapsed());
    }

    #[tokio::test]
    async fn it_ends_with_the_session() {
        let session = session().await;
        session.update_ticking_state(1000.0, false);
        let (sender, ran) = channel();
        session.schedule_in_event_loop(Duration::from_millis(20), move |_| sender.send(()).unwrap());
        session.disconnect("Bye");
        session.wait_for_event_loop().await;
        let ticks = session.ticks();
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(session.ticks(), ticks);
        // Neither ran nor waits anymore. Blocking here would stop the task that has to drop it.
        let dropped = async {
            while ran.try_recv().expect_err("it ran") == TryRecvError::Empty {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(10), dropped).await.expect("it still waits");

        let weak = Arc::downgrade(&session);
        drop(session);
        for _ in 0..100 {
            if weak.strong_count() == 0 {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("the session is still in use");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn who_sends_too_much_has_to_wait() {
        let session = session().await;
        let (go_on, blocked) = channel::<()>();
        let (started, has_started) = oneshot::channel();
        session.execute_in_event_loop(move |_| {
            started.send(()).unwrap();
            let _ = blocked.recv();
        });
        has_started.await.unwrap();
        for _ in 0..MAX_WAITING {
            session.execute_in_event_loop(|_| {});
            session.wait_for_room().await;
        }
        session.execute_in_event_loop(|_| {});
        session.execute_in_event_loop(|_| {});
        let waiting = tokio::time::timeout(Duration::from_millis(20), session.wait_for_room()).await;
        assert!(waiting.is_err());
        go_on.send(()).unwrap();
        session.wait_for_room().await;
    }
}
