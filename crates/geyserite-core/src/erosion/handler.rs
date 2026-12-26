//! Talks to the Erosion plugin after its handshake
//!
//! Ported from: org/geysermc/geyser/erosion/GeyserboundPacketHandlerImpl.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/erosion/GeyserboundPacketHandlerImpl.java
//! Ported from: org/geysermc/geyser/erosion/AbstractGeyserboundPacketHandler.java
//! Ported from: org/geysermc/geyser/erosion/GeyserErosionPacketSender.java

use std::collections::HashMap;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use bedrock_protocol_rs::packet::{sound_events, LevelSoundEventPacket};
use bedrock_protocol_rs::types::Vector3f;
use bytes::Bytes;
use geyserite_protocol_java::packets::serverbound::ServerboundCustomPayloadPacket;
use nbtx::Value;
use parking_lot::Mutex;
use tokio::sync::mpsc::UnboundedSender;

use super::cancellation::cancel;
use super::off_workers;
use super::packet::{
    BackendboundPacket, BlockPos, GeyserboundPacket, PistonEvent, PLUGIN_MESSAGE,
};
use crate::entity::Entity;
use crate::level::block::can_piston_move_block;
use crate::level::block::BlockState;
use crate::level::physics::BlockPositionIterator;
use crate::session::cache::{PistonAction, PistonState};
use crate::session::event_loop::AnswersFrom;
use crate::session::GeyserSession;
use crate::translator::level::block::entity::piston;
use crate::util::block_entity_utils::update_block_entity;
use crate::util::nbt_map::NbtMapExt;

type Completion = Box<dyn FnOnce(&GeyserSession, i32) + Send>;

pub struct ActiveHandler {
    transport: Transport,
    pending: Mutex<Pending>,
    /// Held during a lookup that waits. Java has one game thread, so its protocol only has place
    /// for one of them, with the transaction ID 0.
    lookup: Mutex<()>,
    next_transaction_id: AtomicI32,
}

enum Transport {
    PluginMessages,
    #[cfg_attr(not(any(target_os = "linux", all(test, unix))), expect(dead_code, reason = "only Linux has it"))]
    UnixSocket(Mutex<Option<UnboundedSender<Bytes>>>),
}

/// What waits for an answer. It is cancelled by dropping it.
#[derive(Default)]
struct Pending {
    closed: bool,
    // As in Java these stay after the answer, so a second answer is ignored
    lookup: Option<Sender<i32>>,
    batch_lookup: Option<Sender<Option<Vec<i32>>>>,
    pick_block_lookup: Option<Sender<Vec<(i32, Bytes)>>>,
    async_lookups: HashMap<i32, Completion>,
}

impl ActiveHandler {
    pub(super) fn over_plugin_messages() -> Self {
        Self::new(Transport::PluginMessages)
    }

    /// `socket` takes the packets for the Unix socket
    #[cfg(any(target_os = "linux", all(test, unix)))]
    pub(super) fn over_unix_socket(socket: UnboundedSender<Bytes>) -> Self {
        Self::new(Transport::UnixSocket(Mutex::new(Some(socket))))
    }

    fn new(transport: Transport) -> Self {
        Self {
            transport,
            pending: Mutex::default(),
            lookup: Mutex::default(),
            next_transaction_id: AtomicI32::new(1),
        }
    }

    /// Tells the server who we are
    pub(super) fn initialize(&self, session: &GeyserSession) {
        let uuid = session.player_entity().uuid();
        let java_protocol_version = crate::network::protocol::java_protocol_version();
        self.send(session, &BackendboundPacket::Initialize { uuid, java_protocol_version });
    }

    pub fn send(&self, session: &GeyserSession, packet: &BackendboundPacket) {
        match &self.transport {
            Transport::PluginMessages => session.send_java_packet(&plugin_message(packet)),
            Transport::UnixSocket(socket) => {
                if let Some(socket) = &*socket.lock() {
                    // If the connection just ended, it cancels what waits for an answer
                    let _ = socket.send(packet.encode());
                }
            }
        }
    }

    pub(super) fn close(&self) {
        if let Transport::UnixSocket(socket) = &self.transport {
            socket.lock().take();
        }
        let closed = Pending { closed: true, ..Pending::default() };
        // The lock must not be held while the callbacks are dropped
        let pending = std::mem::replace(&mut *self.pending.lock(), closed);
        drop(pending);
    }

    /// Asks the server for a block and waits for the answer
    pub fn block_at(&self, session: &GeyserSession, position: BlockPos) -> i32 {
        let request = BackendboundPacket::BlockRequest { transaction_id: 0, position };
        self.look_up(session, &request, |pending, answer| pending.lookup = Some(answer))
    }

    /// Asks the server for all blocks of a box and waits for the answer
    pub fn blocks_at(&self, session: &GeyserSession, blocks: &BlockPositionIterator) -> Vec<i32> {
        let request = BackendboundPacket::BatchBlockRequest(blocks.clone());
        let answer = self.look_up(session, &request, |pending, answer| {
            pending.batch_lookup = Some(answer);
        });
        answer.unwrap_or_else(|| {
            // Java has no blocks here either, so what needs them can't go on
            tracing::error!("The server could not look up {blocks:?}");
            cancel()
        })
    }

    /// Asks the server for a block. `then` runs in the event loop once the answer is there.
    pub fn block_at_async(&self, session: &GeyserSession, position: BlockPos, then: Completion) {
        let transaction_id = self.next_transaction_id.fetch_add(1, Ordering::Relaxed);
        {
            let mut pending = self.pending.lock();
            if pending.closed {
                return;
            }
            pending.async_lookups.insert(transaction_id, then);
        }
        self.send(session, &BackendboundPacket::BlockRequest { transaction_id, position });
    }

    /// Who gets the next answer to [`BackendboundPacket::PickBlock`]. Like Java we can handle it,
    /// but never ask: the server picks the block itself.
    pub fn set_pick_block_lookup(&self, answer: Sender<Vec<(i32, Bytes)>>) {
        let mut pending = self.pending.lock();
        if !pending.closed {
            pending.pick_block_lookup = Some(answer);
        }
    }

    fn look_up<T>(
        &self,
        session: &GeyserSession,
        request: &BackendboundPacket,
        set_pending: impl FnOnce(&mut Pending, Sender<T>),
    ) -> T {
        off_workers(|| {
            // The handlers of extensions get other packets when the task ends, but this task waits
            // here. They may look up blocks themselves, so they come before this lookup starts.
            let plugin_message = match self.transport {
                Transport::PluginMessages => {
                    let packet = session.hand_over_at_once(&plugin_message(request));
                    // Java would wait for the answer to a request that an extension keeps
                    Some(packet.unwrap_or_else(|| cancel()))
                }
                Transport::UnixSocket(_) => None,
            };
            let _one_at_a_time = self.lookup.lock();
            let (answer, receiver) = channel();
            {
                let mut pending = self.pending.lock();
                if pending.closed {
                    cancel();
                }
                set_pending(&mut pending, answer);
            }
            match plugin_message {
                Some(packet) => _ = session.send_to_server(&packet),
                None => self.send(session, request),
            }
            let from = match self.transport {
                Transport::PluginMessages => AnswersFrom::Server,
                Transport::UnixSocket(_) => AnswersFrom::Socket,
            };
            session.event_loop().while_looking_up(from, || wait(session, &receiver))
        })
    }

    pub(super) fn handle(&self, session: &GeyserSession, packet: GeyserboundPacket) {
        match packet {
            GeyserboundPacket::Handshake { transport, .. } => {
                // The server starts again
                session.erosion().handler.write().take();
                super::handshake(session, transport);
                self.close();
            }
            GeyserboundPacket::BatchBlockId(blocks) => match &self.pending.lock().batch_lookup {
                Some(answer) => _ = answer.send(Some(blocks)),
                None => {
                    tracing::warn!("Batch block ID packet received with no future to complete.");
                }
            },
            GeyserboundPacket::BlockId { transaction_id, block_id } => {
                if !self.complete(session, transaction_id, block_id) {
                    tracing::warn!("Block ID packet received with no future to complete.");
                }
            }
            GeyserboundPacket::BlockLookupFail { transaction_id } => {
                self.fail(session, transaction_id);
            }
            GeyserboundPacket::PickBlock(components) => {
                if let Some(answer) = &self.pending.lock().pick_block_lookup {
                    let _ = answer.send(components);
                }
            }
            GeyserboundPacket::BlockEntity(nbt) => {
                session.ensure_in_event_loop(move |session| show_block_entity(session, &nbt));
            }
            GeyserboundPacket::BlockPlace { position, block_id } => {
                session.ensure_in_event_loop(move |session| play_place_sound(session, position, block_id));
            }
            GeyserboundPacket::PistonEvent(event) => {
                session.ensure_in_event_loop(move |session| move_piston(session, event));
            }
        }
    }

    /// The server could not look something up
    fn fail(&self, session: &GeyserSession, transaction_id: i32) {
        if let (0, Some(answer)) = (transaction_id, &self.pending.lock().batch_lookup) {
            let _ = answer.send(None);
            return;
        }
        // 0 stands for a batch, so the other IDs are one higher
        self.complete(session, transaction_id - 1, 0);
    }

    /// Hands a block to the lookup that waits for it. Returns whether there is one.
    fn complete(&self, session: &GeyserSession, transaction_id: i32, block_id: i32) -> bool {
        let mut pending = self.pending.lock();
        if let (0, Some(answer)) = (transaction_id, &pending.lookup) {
            let _ = answer.send(block_id);
            return true;
        }
        let Some(then) = pending.async_lookups.remove(&transaction_id) else { return false };
        drop(pending);
        session.execute_in_event_loop(move |session| then(session, block_id));
        true
    }
}

fn plugin_message(packet: &BackendboundPacket) -> ServerboundCustomPayloadPacket {
    ServerboundCustomPayloadPacket::new(PLUGIN_MESSAGE.to_owned(), packet.encode().to_vec())
}

fn wait<T>(session: &GeyserSession, answer: &Receiver<T>) -> T {
    loop {
        match answer.recv_timeout(Duration::from_secs(1)) {
            Ok(answer) => return answer,
            // Nobody else may notice that the client is gone while we wait here
            Err(RecvTimeoutError::Timeout) if !session.upstream().read().is_closed() => {}
            Err(_) => cancel(),
        }
    }
}

fn show_block_entity(session: &GeyserSession, nbt: &Value) {
    if let Value::Compound(tag) = nbt {
        update_block_entity(session, nbt, (tag.int("x"), tag.int("y"), tag.int("z")));
    }
}

fn play_place_sound(session: &GeyserSession, (x, y, z): BlockPos, block_id: i32) {
    session.send_packet(&LevelSoundEventPacket {
        sound: sound_events::PLACE,
        position: Vector3f::new(x as f32, y as f32, z as f32),
        extra_data: session.bedrock_block_id(block_id) as i32,
        identifier: ":".to_string(),
        baby_sound: false,
        relative_volume_disabled: false,
        entity_unique_id: 0,
        fire_at_position: None,
    });
    session.set_last_block_place_position(None);
    session.set_last_block_placed_item_id(None);
}

fn move_piston(session: &GeyserSession, event: PistonEvent) {
    let Some(direction) = BlockState::from_java_id(event.block_id).facing() else {
        tracing::error!("The block {} of a piston event has no direction", event.block_id);
        return;
    };
    let action = if event.is_extend { PistonAction::Pushing } else { PistonAction::Pulling };
    let mut blocks = event.attached_blocks;
    blocks.retain(|(_, state)| can_piston_move_block(*state, event.is_extend));

    let known = session.piston_cache().read().get_piston(&event.position).cloned();
    let piston = known.unwrap_or_else(|| {
        PistonState::new(event.position, direction, event.is_sticky, !event.is_extend)
    });
    piston::start(session, piston, action, blocks.into_iter().collect());
}
