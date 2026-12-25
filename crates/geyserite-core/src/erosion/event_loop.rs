//! Runs what may wait for an answer of the Erosion plugin
//!
//! In Java the game thread waits, while the network thread receives the answer. We handle packets
//! where we receive them, which is fine as long as nothing waits. So from the handshake on the
//! packets of the server are queued for a task of their own, and only what Java handles in the
//! network thread is handled at once.
//!
//! Ported from: org/geysermc/geyser/erosion/ErosionCancellationException.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/erosion/ErosionCancellationException.java

use std::any::Any;
use std::future::{poll_fn, Future};
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::pin::pin;
use std::sync::{Arc, OnceLock};

use futures::FutureExt;
use geyserite_protocol_java::packets::clientbound::{
    ClientboundChunkBatchFinishedPacket, ClientboundChunkBatchStartPacket,
    ClientboundCustomPayloadPacket, ClientboundDisconnectPacket, ClientboundKeepAlivePacket,
    ClientboundLowDiskSpaceWarningPacket, ClientboundStartConfigurationPacket,
    ClientboundTransferPacket,
};
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::{MinecraftPacket, ProtocolState, MINECRAFT_CODEC};
use tokio::runtime::{Handle, RuntimeFlavor};
use tokio::sync::{mpsc, oneshot};

use super::packet::PLUGIN_MESSAGE;
use crate::network::java_handler::JavaPacketHandler;
use crate::session::GeyserSession;

type Task = Box<dyn FnOnce(&GeyserSession) + Send>;

/// Unwinds the stack if a lookup is cancelled, like the exception of Java. It is no panic: nothing
/// is printed, and [`run`] or [`run_packet`] catch it.
pub struct ErosionCancellation;

pub(super) fn cancel() -> ! {
    resume_unwind(Box::new(ErosionCancellation))
}

/// The tasks that wait for their turn. It isn't started before a handshake.
#[derive(Default)]
pub(super) struct EventLoop(OnceLock<mpsc::UnboundedSender<Task>>);

impl EventLoop {
    pub fn start(&self, session: &Arc<GeyserSession>) {
        self.0.get_or_init(|| {
            let (sender, mut tasks) = mpsc::unbounded_channel::<Task>();
            // The session owns the sender, so this ends with the session
            let session = Arc::downgrade(session);
            tokio::spawn(async move {
                while let Some(task) = tasks.recv().await {
                    let Some(session) = session.upgrade() else { return };
                    let run = || run(&session, || task(&session));
                    if catch_unwind(AssertUnwindSafe(run)).is_err() {
                        tracing::error!("A task of the session failed");
                    }
                }
            });
            sender
        });
    }
}

/// Runs something after the packets that wait already, or at once without a queue
pub fn execute(session: &GeyserSession, task: impl FnOnce(&GeyserSession) + Send + 'static) {
    match session.erosion().event_loop.0.get() {
        Some(tasks) => _ = tasks.send(Box::new(task)),
        None => task(session),
    }
}

/// Runs something that may look up blocks. If that is cancelled, the rest of the task is skipped.
///
/// Ported from: `GeyserSession.executeRunnable`
pub fn run(session: &GeyserSession, task: impl FnOnce()) {
    let task = || catch_unwind(AssertUnwindSafe(task));
    let result = if session.erosion().is_active() { off_workers(task) } else { task() };
    if let Err(payload) = result {
        ignore_cancellation(payload);
    }
}

/// Like [`run`] for a packet of the client. Gives `cancelled` if it was cancelled.
pub async fn run_packet<T>(
    session: &GeyserSession,
    cancelled: T,
    packet: impl Future<Output = T>,
) -> T {
    let mut packet = pin!(AssertUnwindSafe(packet).catch_unwind());
    let result = poll_fn(|context| {
        let mut poll = || packet.as_mut().poll(context);
        if session.erosion().is_active() { off_workers(poll) } else { poll() }
    });
    result.await.unwrap_or_else(|payload| {
        ignore_cancellation(payload);
        cancelled
    })
}

fn ignore_cancellation(payload: Box<dyn Any + Send>) {
    if payload.is::<ErosionCancellation>() {
        tracing::debug!("Caught ErosionCancellation");
    } else {
        resume_unwind(payload);
    }
}

/// Tells the runtime that the thread may wait, for an answer or for a lock of someone who waits
/// for one. Otherwise there may be no thread left to receive the answer.
pub(super) fn off_workers<T>(task: impl FnOnce() -> T) -> T {
    let has_other_threads = Handle::try_current()
        .is_ok_and(|runtime| runtime.runtime_flavor() == RuntimeFlavor::MultiThread);
    if has_other_threads { tokio::task::block_in_place(task) } else { task() }
}

/// Handles a packet of the Java server in the game state
pub async fn handle_game_packet(
    session: &GeyserSession,
    game: &Arc<JavaPacketHandler>,
    packet: RawPacket,
) {
    let Some(tasks) = session.erosion().event_loop.0.get() else {
        game.handle_packet(&packet);
        return;
    };
    if runs_on_network_thread(&packet) {
        game.handle_packet(&packet);
        return;
    }
    let starts_configuration = is::<ClientboundStartConfigurationPacket>(&packet);
    if starts_configuration {
        // The server does not answer any more, so nothing may keep the queue waiting
        session.erosion().reset();
    }
    let game = game.clone();
    let (handled, is_handled) = oneshot::channel();
    let _ = tasks.send(Box::new(move |_| {
        game.handle_packet(&packet);
        let _ = handled.send(());
    }));
    if starts_configuration {
        // The next packet has to be read in the configuration state
        let _ = is_handled.await;
    }
}

fn is<T: 'static>(packet: &RawPacket) -> bool {
    MINECRAFT_CODEC
        .get_registry(ProtocolState::Game)
        .is_some_and(|registry| registry.get_clientbound_id::<T>() == Some(packet.id))
}

/// Ported from: `MinecraftPacket.shouldRunOnGameThread` of MCProtocolLib
fn runs_on_network_thread(packet: &RawPacket) -> bool {
    if is::<ClientboundCustomPayloadPacket>(packet) {
        // Java puts the other channels into the event loop later
        let mut data = packet.data.clone();
        return ClientboundCustomPayloadPacket::deserialize(&mut data)
            .is_ok_and(|payload| payload.channel == PLUGIN_MESSAGE);
    }
    is::<ClientboundKeepAlivePacket>(packet)
        || is::<ClientboundDisconnectPacket>(packet)
        || is::<ClientboundTransferPacket>(packet)
        || is::<ClientboundChunkBatchStartPacket>(packet)
        || is::<ClientboundChunkBatchFinishedPacket>(packet)
        || is::<ClientboundLowDiskSpaceWarningPacket>(packet)
}
