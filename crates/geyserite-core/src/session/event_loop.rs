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
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicIsize, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, OnceLock, Weak};
use std::time::{Duration, Instant};

use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::ProtocolState;
use parking_lot::Mutex;
use tokio::sync::{oneshot, watch};
use tokio::time::Instant as Time;

use super::GeyserSession;
use crate::erosion::{self, ErosionCancellation};
use crate::network::java_handler::JavaPacketHandler;
use crate::network::unhandled_packets::{java_packet_name, log_failure};
use crate::privacy::runtime_detail;

/// How many tasks may wait before the connections have to wait, too
const MAX_WAITING: usize = 1024;

/// How many bytes of packets may wait before the connections have to wait. What comes after that stays with
/// the sender, as nobody takes it out of the socket. One more packet always fits, whatever its size.
const MAX_WAITING_BYTES: usize = 1024 * 1024;

/// How many bytes may wait for all players together, at least. If there are more, whoever has more than their share
/// has to wait until their own packets are translated. That never depends on the others, so everybody gets on.
const MAX_WAITING_BYTES_OF_ALL: usize = 8 * 1024 * 1024;

/// The part of the memory limit that may wait if that is more. Without a limit it is as if there was 1 GiB.
const WAITING_PART: u64 = 8;
const USUAL_MEMORY: u64 = 1024 * 1024 * 1024;

/// How many bytes may wait while a task waits for an answer of the server. The answer comes after them, so
/// the connection has to go on. A server that never answers can't fill the memory this way. The largest
/// packet has 8 MiB and has to fit besides the others.
const MAX_WAITING_BYTES_IN_LOOKUP: usize = 12 * 1024 * 1024;

/// What a task needs besides its packet, or tiny packets would cost nothing
const TASK_OVERHEAD: usize = 256;

/// How long a session may go on while others wait for the thread
const MAX_TURN: Duration = Duration::from_millis(1);

/// How many packets that arrived together are translated before a look at the clock. Large ones never do.
const PACKETS_WITHOUT_LOOK: usize = 8;

thread_local! {
    /// The session whose task runs in this thread
    static CURRENT: Cell<Option<u64>> = const { Cell::new(None) };
}

#[derive(Default)]
pub struct EventLoop {
    /// The session owns the only sender, so the loop ends with the session
    tasks: OnceLock<small_queue::Sender<Task>>,
    waiting: AtomicUsize,
    waiting_bytes: Arc<AtomicUsize>,
    /// Missing for [`ALL`]
    all: OnceLock<&'static AllWaiting>,
    /// Whether a task waits for an answer, and who reads that
    looks_up: watch::Sender<Option<AnswersFrom>>,
    /// What runs later, by its time and then in the order of the calls
    scheduled: Mutex<Scheduled>,
}

#[derive(Default)]
struct Scheduled {
    tasks: BTreeMap<(Time, u64), Box<dyn FnOnce(Arc<GeyserSession>) + Send>>,
    count: u64,
}

/// The connection over which the answer to a lookup of Erosion comes
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AnswersFrom {
    /// Between the other packets of the server
    Server,
    /// The Unix socket of Erosion
    Socket,
}

struct Task {
    work: Work,
    size: WaitingBytes,
}

enum Work {
    Run(Box<dyn FnOnce(&GeyserSession) + Send>),
    /// Packets of the Java server that arrived together
    Packets(Arc<JavaPacketHandler>, Vec<RawPacket>),
}

impl Work {
    /// How many tasks these are, as every packet is one
    fn count(&self) -> usize {
        match self {
            Self::Run(_) => 1,
            Self::Packets(_, packets) => packets.len(),
        }
    }
}

/// What waits in the event loops of all players
struct AllWaiting {
    bytes: AtomicUsize,
    /// How many of them have something. For a moment it can be less than none, if somebody was faster.
    sessions: AtomicIsize,
    max_bytes: usize,
}

static ALL: LazyLock<AllWaiting> = LazyLock::new(|| AllWaiting::new(crate::memory::limit().unwrap_or(USUAL_MEMORY)));

impl AllWaiting {
    fn new(memory: u64) -> Self {
        let max_bytes = usize::try_from(memory / WAITING_PART).unwrap_or(usize::MAX).max(MAX_WAITING_BYTES_OF_ALL);
        Self { bytes: AtomicUsize::new(0), sessions: AtomicIsize::new(0), max_bytes }
    }

    /// How many bytes a session may have
    fn share(&self) -> usize {
        if self.bytes.load(Ordering::Relaxed) <= self.max_bytes {
            return MAX_WAITING_BYTES;
        }
        let sessions = self.sessions.load(Ordering::Relaxed).max(1) as usize;
        (self.max_bytes / sessions).min(MAX_WAITING_BYTES)
    }
}

/// Counts as waiting until it is dropped, which also happens if the task fails or never runs
struct WaitingBytes {
    session: Arc<AtomicUsize>,
    all: &'static AllWaiting,
    size: usize,
}

impl WaitingBytes {
    fn new(event_loop: &EventLoop, size: usize) -> Self {
        let (session, all) = (event_loop.waiting_bytes.clone(), event_loop.all());
        all.bytes.fetch_add(size, Ordering::Relaxed);
        if session.fetch_add(size, Ordering::Relaxed) == 0 {
            all.sessions.fetch_add(1, Ordering::Relaxed);
        }
        Self { session, all, size }
    }
}

impl Drop for WaitingBytes {
    fn drop(&mut self) {
        self.all.bytes.fetch_sub(self.size, Ordering::Relaxed);
        if self.session.fetch_sub(self.size, Ordering::Relaxed) == self.size {
            self.all.sessions.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

impl EventLoop {
    /// The bytes of the packets that wait for their turn, and of the one whose turn it is
    pub(crate) fn waiting_bytes(&self) -> usize {
        self.waiting_bytes.load(Ordering::Relaxed)
    }

    fn all(&self) -> &'static AllWaiting {
        self.all.get().copied().unwrap_or(&ALL)
    }

    fn has_room(&self) -> bool {
        self.waiting.load(Ordering::Relaxed) <= MAX_WAITING && self.waiting_bytes() <= self.all().share()
    }

    /// Lets the connection with the answer go on while a task waits for that
    pub(crate) fn while_looking_up<T>(&self, from: AnswersFrom, wait: impl FnOnce() -> T) -> T {
        struct Done<'a>(&'a watch::Sender<Option<AnswersFrom>>);
        impl Drop for Done<'_> {
            fn drop(&mut self) {
                self.0.send_replace(None);
            }
        }
        self.looks_up.send_replace(Some(from));
        let _done = Done(&self.looks_up);
        wait()
    }
}

/// The session whose task runs in this thread right now, see [`GeyserSession::session_id`]
pub(crate) fn current_session() -> Option<u64> {
    CURRENT.get()
}

impl GeyserSession {
    pub(crate) fn event_loop(&self) -> &EventLoop {
        &self.event_loop
    }

    /// From now on what happens waits for its turn. Until then, as in most tests, it happens at
    /// once.
    pub fn start_event_loop(self: &Arc<Self>) {
        self.event_loop.tasks.get_or_init(|| {
            let (sender, tasks) = small_queue::unbounded();
            tokio::spawn(run_tasks(Arc::downgrade(self), tasks));
            sender
        });
    }

    /// Runs something after everything that waits already. It may look up blocks: if that is
    /// cancelled, the rest of the task is skipped.
    ///
    /// Ported from: `GeyserSession.executeInEventLoop`
    pub fn execute_in_event_loop(&self, task: impl FnOnce(&GeyserSession) + Send + 'static) {
        self.execute_packet_in_event_loop(0, task);
    }

    /// Like [`Self::execute_in_event_loop`], for a task with a packet of so many bytes
    pub(crate) fn execute_packet_in_event_loop(
        &self,
        size: usize,
        task: impl FnOnce(&GeyserSession) + Send + 'static,
    ) {
        match self.event_loop.tasks.get() {
            Some(tasks) => self.queue(tasks, size, Work::Run(Box::new(task))),
            None => erosion::run(self, || task(self)),
        }
    }

    /// Like [`Self::execute_packet_in_event_loop`] for each of these packets, which are translated one after the other
    pub(crate) fn translate_in_event_loop(&self, handler: &Arc<JavaPacketHandler>, packets: Vec<RawPacket>) {
        match self.event_loop.tasks.get() {
            Some(tasks) => {
                let size = packets.iter().map(|packet| packet.data.len()).sum();
                self.queue(tasks, size, Work::Packets(handler.clone(), packets));
            }
            None => packets.iter().for_each(|packet| erosion::run(self, || translate_java(self, handler, packet))),
        }
    }

    fn queue(&self, tasks: &small_queue::Sender<Task>, size: usize, work: Work) {
        let count = work.count();
        self.event_loop.waiting.fetch_add(count, Ordering::Relaxed);
        let size = WaitingBytes::new(&self.event_loop, size + count * TASK_OVERHEAD);
        // Fails only if the whole runtime ends
        let _ = tasks.send(Task { work, size });
    }

    /// Runs something later, if the session is still open then
    ///
    /// Ported from: `GeyserSession.scheduleInEventLoop`
    pub fn schedule_in_event_loop(&self, delay: Duration, task: impl FnOnce(Arc<GeyserSession>) + Send + 'static) {
        let Some(session) = self.get_arc() else {
            tracing::warn!("Cannot schedule task: session Arc not available");
            return;
        };
        if self.is_closed() {
            return;
        }
        let time = Time::now() + delay;
        {
            let mut scheduled = self.event_loop.scheduled.lock();
            let number = scheduled.count;
            scheduled.count += 1;
            scheduled.tasks.insert((time, number), Box::new(task));
        }
        tokio::spawn(async move {
            tokio::time::sleep_until(time).await;
            session.clone().execute_in_event_loop(move |_| {
                // Timers of the same moment come in any order. As each runs the first task, and not its
                // own, the order of the tasks is right, and it is time for all of them.
                let next = session.event_loop.scheduled.lock().tasks.pop_first();
                if let Some((_, task)) = next.filter(|_| !session.is_closed()) {
                    task(session);
                }
            });
        });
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
        self.wait_for_room_from(AnswersFrom::Server).await;
    }

    /// Like [`Self::wait_for_room`], for one of the connections that can have answers for a lookup
    pub(crate) async fn wait_for_room_from(&self, connection: AnswersFrom) {
        if !self.event_loop.has_room() {
            self.wait_until_done(connection).await;
        }
    }

    /// Waits until everything is done that waits now, or until a task needs what this connection reads next
    pub(crate) async fn wait_until_done(&self, connection: AnswersFrom) {
        // The server never waits for the socket, or it would not hear that the player should leave
        let goes_on = |looks_up: &Option<AnswersFrom>| match connection {
            AnswersFrom::Server => looks_up.is_some(),
            AnswersFrom::Socket => *looks_up == Some(AnswersFrom::Socket),
        };
        let mut looks_up = self.event_loop.looks_up.subscribe();
        if !goes_on(&looks_up.borrow_and_update()) {
            tokio::select! {
                () = self.wait_for_event_loop() => return,
                _ = looks_up.wait_for(goes_on) => {}
            }
        }
        // The answer wasn't read yet, so waiting for the task would never end
        let waiting = self.event_loop.waiting_bytes();
        if waiting > MAX_WAITING_BYTES_IN_LOOKUP {
            tracing::warn!(
                "Disconnecting {}: their server sent {} MiB instead of the answer to a lookup of Erosion",
                runtime_detail(&self.bedrock_username()),
                waiting / (1024 * 1024)
            );
            self.disconnect("The server sent too much at once.");
        }
    }
}

async fn run_tasks(session: Weak<GeyserSession>, mut tasks: small_queue::Receiver<Task>) {
    let mut turn_started = Instant::now();
    while let Some(Task { work, size }) = next_task(&mut tasks, &mut turn_started).await {
        let Some(session) = session.upgrade() else { return };
        session.event_loop.waiting.fetch_sub(work.count(), Ordering::Relaxed);
        match work {
            Work::Run(run) => take_turn(&session, run),
            Work::Packets(handler, packets) => {
                for (index, packet) in packets.into_iter().enumerate() {
                    if index % PACKETS_WITHOUT_LOOK == PACKETS_WITHOUT_LOOK - 1 {
                        let_others_run(&mut turn_started).await;
                    }
                    take_turn(&session, |session| translate_java(session, &handler, &packet));
                }
            }
        }
        // The packets themselves are gone
        drop(size);
    }
}

fn take_turn(session: &GeyserSession, task: impl FnOnce(&GeyserSession)) {
    CURRENT.set(Some(session.session_id()));
    run_task(session, task);
    // The handlers of extensions get what the task sent. If one is cancelled, the others follow.
    while session.network().has_packet_handlers() && session.network().has_outgoing() {
        run_task(session, GeyserSession::hand_over_packets);
    }
    CURRENT.set(None);
}

fn translate_java(session: &GeyserSession, handler: &JavaPacketHandler, packet: &RawPacket) {
    let name = || java_packet_name(ProtocolState::Game, packet.id).unwrap_or("of an unknown type");
    translate_named(session, name, || handler.handle_packet(packet));
}

/// Runs something for a session. If it fails, that ends in the log.
pub(crate) fn run_task(session: &GeyserSession, task: impl FnOnce(&GeyserSession)) {
    let Err(panic) = catch_unwind(AssertUnwindSafe(|| erosion::run(session, || task(session)))) else { return };
    tracing::error!(
        "Error thrown in session of {}: {}",
        runtime_detail(&session.bedrock_username()),
        runtime_detail(panic_message(&*panic))
    );
}

async fn let_others_run(turn_started: &mut Instant) {
    if turn_started.elapsed() > MAX_TURN {
        tokio::task::yield_now().await;
        *turn_started = Instant::now();
    }
}

async fn next_task(tasks: &mut small_queue::Receiver<Task>, turn_started: &mut Instant) -> Option<Task> {
    let_others_run(turn_started).await;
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
    translate_named(session, || packet, translator);
}

/// Like [`translate`], for a packet whose name is only looked up if it is needed
fn translate_named<'a>(session: &GeyserSession, packet: impl FnOnce() -> &'a str, translator: impl FnOnce()) {
    if session.is_closed() {
        return;
    }
    let Err(panic) = catch_unwind(AssertUnwindSafe(translator)) else { return };
    if panic.is::<ErosionCancellation>() {
        tracing::debug!("Caught ErosionCancellation");
        return;
    }
    log_failure(session, packet(), &runtime_detail(panic_message(&*panic)).to_string());
}

/// The text of a panic, for the log
pub(crate) fn panic_message(panic: &(dyn Any + Send)) -> &str {
    let text = panic.downcast_ref::<String>().map(String::as_str);
    text.or_else(|| panic.downcast_ref::<&str>().copied()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use super::*;

    async fn session() -> Arc<GeyserSession> {
        session_among(Box::leak(Box::new(AllWaiting::new(0)))).await
    }

    /// Other tests don't count, as they run at the same time
    async fn session_among(all: &'static AllWaiting) -> Arc<GeyserSession> {
        let session = GeyserSession::shared_for_test().await;
        session.event_loop.all.set(all).ok().unwrap();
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

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn tasks_for_later_keep_their_order() {
        let session = session().await;
        let order = Arc::new(Mutex::new(vec![]));
        for index in 0..500 {
            let order = order.clone();
            // Later calls for an earlier time go first
            let (delay, index) = if index < 250 { (1000, index + 250) } else { (50, index - 250) };
            session.schedule_in_event_loop(Duration::from_millis(delay), move |_| order.lock().push(index));
        }
        while order.lock().len() < 500 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(*order.lock(), (0..500).collect::<Vec<_>>());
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
        let (sender, ran) = oneshot::channel();
        session.schedule_in_event_loop(Duration::from_millis(20), move |_| sender.send(()).unwrap());
        session.disconnect("Bye");
        session.wait_for_event_loop().await;
        let ticks = session.ticks();
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(session.ticks(), ticks);
        // Neither ran nor waits anymore
        assert!(ran.await.is_err());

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

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn few_large_packets_have_to_wait_as_well() {
        // The largest that Java sends
        const LARGEST: usize = 8 * 1024 * 1024;
        let session = session().await;
        let (go_on, blocked) = channel::<()>();
        session.execute_in_event_loop(move |_| blocked.recv().unwrap());
        for _ in 0..3 {
            session.execute_packet_in_event_loop(MAX_WAITING_BYTES / 4, |_| {});
            session.wait_for_room().await;
        }
        session.execute_packet_in_event_loop(LARGEST, |_| {});
        let waiting = tokio::time::timeout(Duration::from_millis(20), session.wait_for_room()).await;
        assert!(waiting.is_err());
        assert!(session.event_loop().waiting_bytes() > LARGEST);
        go_on.send(()).unwrap();
        // One that is larger than the limit fits, too, so nobody waits forever
        for _ in 0..3 {
            session.execute_packet_in_event_loop(LARGEST, |_| {});
            tokio::time::timeout(Duration::from_secs(5), session.wait_for_room()).await.unwrap();
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 12)]
    async fn all_players_share_what_may_wait() {
        const PLAYERS: usize = 10;
        const PACKET: usize = 100 * 1024;
        // The container of 64 MB, and larger ones
        let mib = 1024 * 1024;
        assert_eq!([64, 1024].map(|memory| AllWaiting::new(memory * 1024 * 1024).max_bytes), [8 * mib, 128 * mib]);
        let all: &AllWaiting = Box::leak(Box::new(AllWaiting::new(64 * 1024 * 1024)));
        let mut players = vec![];
        for _ in 0..PLAYERS {
            let session = session_among(all).await;
            let (go_on, blocked) = channel::<()>();
            session.execute_in_event_loop(move |_| _ = blocked.recv());
            players.push((session, go_on));
        }
        // What the server of each of them can send while nothing is translated
        for round in 0..30 {
            for (session, _) in &players {
                if session.event_loop.has_room() {
                    session.execute_packet_in_event_loop(PACKET, |_| {});
                }
            }
            assert!(all.bytes.load(Ordering::Relaxed) <= MAX_WAITING_BYTES_OF_ALL + PLAYERS * 2 * PACKET, "{round}");
        }
        assert!(all.bytes.load(Ordering::Relaxed) > MAX_WAITING_BYTES_OF_ALL);
        assert!(players.iter().all(|(session, _)| !session.event_loop.has_room()));
        // Somebody new still gets everything, one packet after the other
        let late = session_among(all).await;
        for _ in 0..20 {
            late.execute_packet_in_event_loop(8 * 1024 * 1024, |_| {});
            tokio::time::timeout(Duration::from_secs(5), late.wait_for_room()).await.expect("they starve");
        }
        drop(late);
        for (session, go_on) in players {
            go_on.send(()).unwrap();
            session.wait_for_room().await;
            session.wait_for_event_loop().await;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
        assert_eq!((all.bytes.load(Ordering::Relaxed), all.sessions.load(Ordering::Relaxed)), (0, 0));
    }

    #[tokio::test]
    async fn what_failed_or_was_skipped_does_not_wait_anymore() {
        let session = session().await;
        let nothing_waits = || async {
            session.wait_for_event_loop().await;
            tokio::task::yield_now().await;
            assert_eq!(session.event_loop().waiting_bytes(), 0);
        };
        session.execute_packet_in_event_loop(1000, |_| panic!("this is meant to happen"));
        session.execute_packet_in_event_loop(1000, |session| translate(session, "Broken", || panic!("this too")));
        assert_eq!(session.event_loop().waiting_bytes(), 2 * (1000 + TASK_OVERHEAD));
        nothing_waits().await;
        session.disconnect("Bye");
        session.execute_packet_in_event_loop(1000, |session| translate(session, "Late", || unreachable!()));
        nothing_waits().await;
    }
}
