//! What happens with a server that has the Erosion plugin, and with one that doesn't

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::Arc;
use std::time::Duration;

use bedrock_protocol_rs::packet::{
    BlockEntityDataPacket, LevelSoundEventPacket, PlayerActionType, PlayerAuthInputData, PlayerAuthInputPacket,
    PlayerBlockActionData, SetTimePacket, UpdateBlockPacket,
};
use bytes::{Buf, BufMut, BytesMut};
use futures::FutureExt;
use geyserite_api::network::message::{HandlerState, PacketMessage};
use geyserite_api::{DefineNetworkChannelsState, GeyserConnection};
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::packets::clientbound::*;
use geyserite_protocol_java::packets::serverbound::{
    Direction, PlayerActionStatus, ServerboundCustomPayloadPacket, ServerboundPlayerActionPacket,
};
use geyserite_protocol_java::{MinecraftPacket, ProtocolState, MINECRAFT_CODEC};
use nbtx::Value;
use parking_lot::Mutex;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixListener;
use uuid::Uuid;

use super::packet::{BackendboundPacket, BlockPos, PistonEvent, PLUGIN_MESSAGE};
use super::*;
use crate::geyser::Geyser;
use crate::level::block::java_block::{state, JavaBlock};
use crate::level::physics::BlockPositionIterator;
use crate::network::api::{bedrock_channel, define_event, java_channel};
use crate::network::java_handler::JavaPacketHandler;
use crate::network::DownstreamSession;
use crate::session::cache::PistonAction;
use crate::session::event_loop::translate;
use crate::session::geyser_session_adapter::handle_game_packet;
use crate::session::lifecycle::SessionConnection;
use crate::translator::protocol::bedrock::player_auth_input::tests::{place, standing_player};
use crate::translator::protocol::java::custom_payload::JavaCustomPayloadTranslator;
use crate::translator::PacketTranslator;

const PLAYER: Uuid = Uuid::from_u128(7);
const HANDSHAKE: GeyserboundPacket =
    GeyserboundPacket::Handshake { version: 0, transport: TransportType::Tcp, capabilities: vec![] };

async fn session() -> Arc<GeyserSession> {
    let session = standing_player().await;
    session.player_entity().base().set_uuid(PLAYER);
    session.sent_java_packets.lock().clear();
    session.sent_packets.lock().clear();
    session
}

async fn session_with_erosion() -> Arc<GeyserSession> {
    let session = session().await;
    session.start_event_loop();
    reply(&session, HANDSHAKE);
    assert!(session.erosion().is_active());
    settle(&session).await;
    session.sent_java_packets.lock().clear();
    session
}

/// The server sends something as a plugin message
fn reply(session: &GeyserSession, packet: GeyserboundPacket) {
    receive(session, packet.encode());
}

/// Waits for everything in the queue
async fn settle(session: &GeyserSession) {
    session.wait_for_event_loop().await;
}

/// What we asked the server since the last call
fn requests(session: &GeyserSession) -> Vec<BackendboundPacket> {
    let mut requests = vec![];
    session.sent_java_packets.lock().retain(|(id, data)| {
        let mut data = data.clone();
        if *id != ServerboundCustomPayloadPacket::PACKET_ID {
            return true;
        }
        let channel_length = data.get_u8() as usize;
        assert_eq!(data.split_to(channel_length), PLUGIN_MESSAGE);
        requests.push(BackendboundPacket::decode(data).unwrap());
        false
    });
    requests
}

async fn next_requests(session: &GeyserSession) -> Vec<BackendboundPacket> {
    loop {
        let requests = requests(session);
        if !requests.is_empty() {
            return requests;
        }
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
}

/// A server that answers every request, with air where it doesn't have a block
fn serve(session: &Arc<GeyserSession>, blocks: impl Into<HashMap<BlockPos, i32>>) {
    let (session, blocks) = (session.clone(), blocks.into());
    let block = move |position: BlockPos| blocks.get(&position).copied().unwrap_or(0);
    tokio::spawn(async move {
        while !session.is_closed() {
            for request in next_requests(&session).await {
                match request {
                    BackendboundPacket::BlockRequest { transaction_id, position } => {
                        let block_id = block(position);
                        reply(&session, GeyserboundPacket::BlockId { transaction_id, block_id });
                    }
                    BackendboundPacket::BatchBlockRequest(mut iter) => {
                        let mut ids = vec![];
                        while iter.has_next() {
                            ids.push(block((iter.x(), iter.y(), iter.z())));
                            iter.next();
                        }
                        reply(&session, GeyserboundPacket::BatchBlockId(ids));
                    }
                    other => panic!("nobody asks for {other:?}"),
                }
            }
        }
    });
}

/// Runs something in a thread of the runtime, like the session does
fn spawn<T: Send + 'static>(
    session: &Arc<GeyserSession>,
    task: impl FnOnce(&GeyserSession) -> T + Send + 'static,
) -> tokio::task::JoinHandle<Option<T>> {
    let session = session.clone();
    tokio::spawn(async move {
        let mut result = None;
        run(&session, || result = Some(task(&session)));
        result
    })
}

fn raw<P: MinecraftPacket + 'static>(packet: &P) -> RawPacket {
    let mut data = BytesMut::new();
    packet.serialize(&mut data);
    let registry = MINECRAFT_CODEC.get_registry(ProtocolState::Game).unwrap();
    RawPacket::new(registry.get_clientbound_id::<P>().unwrap(), data.freeze())
}

fn piston_event(raw_type: u8) -> RawPacket {
    raw(&ClientboundBlockEventPacket {
        position: geyserite_protocol_java::packets::BlockPos { x: 6, y: 64, z: 8 },
        raw_type,
        raw_value: 5, // East
        block_id: JavaBlock::by_identifier("sticky_piston").unwrap().registry_id(),
    })
}

fn sticky_piston() -> i32 {
    state("sticky_piston", &[("facing", "east"), ("extended", "false")]).java_id()
}

fn stone() -> i32 {
    state("stone", &[]).java_id()
}

fn is_air(session: &GeyserSession, (x, y, z): BlockPos) -> bool {
    session.chunk_cache().read().get_block_at(x, y, z) == 0
}

#[tokio::test]
async fn without_the_plugin_everything_is_done_at_once() {
    let session = session().await;
    let game = Arc::new(JavaPacketHandler::new(session.clone()));

    // An answer without a handshake is ignored
    reply(&session, GeyserboundPacket::BlockId { transaction_id: 0, block_id: 5 });
    assert!(!session.erosion().is_active());

    assert_eq!(session.get_block_at(8, 63, 8), stone());
    let mut floor = BlockPositionIterator::from_min_max(8, 63, 8, 8, 64, 9);
    assert_eq!(session.get_blocks_at(&mut floor), [stone(), stone(), 0, 0]);
    let (sender, blocks) = channel();
    session.get_block_at_async((8, 63, 8), move |_, block| sender.send(block).unwrap());
    assert_eq!(blocks.try_recv(), Ok(stone()));

    place(&session, (6, 64, 8), "sticky_piston");
    place(&session, (7, 64, 8), "stone");
    // It doesn't wait for anything
    handle_game_packet(&session, &game, piston_event(0)).now_or_never().unwrap();
    assert!(is_air(&session, (7, 64, 8)));
    session.tick();
    assert!(session.sent_java_packets.lock().is_empty());
}

#[tokio::test]
async fn only_floodgate_allows_a_handshake() {
    Geyser::init(Default::default(), None);
    let session = session().await;
    let packet =
        ClientboundCustomPayloadPacket { channel: PLUGIN_MESSAGE.into(), data: HANDSHAKE.encode().into() };
    JavaCustomPayloadTranslator.translate(&session, packet);
    assert!(!session.erosion().is_active());
    assert!(session.sent_java_packets.lock().is_empty());
}

#[tokio::test]
async fn the_handshake_is_answered_with_who_we_are() {
    let session = session().await;
    reply(&session, HANDSHAKE);
    let java_protocol_version = crate::network::protocol::java_protocol_version();
    assert_eq!(
        requests(&session),
        [BackendboundPacket::Initialize { uuid: PLAYER, java_protocol_version }]
    );
    settle(&session).await;
    // The server knows the blocks better
    assert!(is_air(&session, (8, 63, 8)));

    let registry = MINECRAFT_CODEC.get_registry(ProtocolState::Game).unwrap();
    assert_eq!(
        registry.get_serverbound_id::<ServerboundCustomPayloadPacket>(),
        Some(ServerboundCustomPayloadPacket::PACKET_ID)
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn the_server_answers_which_blocks_there_are() {
    let session = session_with_erosion().await;
    let single = spawn(&session, |session| session.get_block_at(-1, 70, 3));
    let request = BackendboundPacket::BlockRequest { transaction_id: 0, position: (-1, 70, 3) };
    assert_eq!(next_requests(&session).await, [request]);
    reply(&session, GeyserboundPacket::BlockId { transaction_id: 0, block_id: 42 });
    assert_eq!(single.await.unwrap(), Some(42));

    let positions = BlockPositionIterator::from_min_max(0, 0, 0, 1, 0, 1);
    let batch = spawn(&session, {
        let mut positions = positions.clone();
        move |session| session.get_blocks_at(&mut positions)
    });
    assert_eq!(next_requests(&session).await, [BackendboundPacket::BatchBlockRequest(positions)]);
    // A single lookup may fail in the meantime, but none is waiting
    reply(&session, GeyserboundPacket::BlockLookupFail { transaction_id: 9 });
    reply(&session, GeyserboundPacket::BatchBlockId(vec![1, 2, 3, 4]));
    assert_eq!(batch.await.unwrap(), Some(vec![1, 2, 3, 4]));
}

/// Extensions get the packets of a task when it ends, but a lookup can't wait for that
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn lookups_do_not_wait_for_the_handlers_of_extensions() {
    let session = session_with_erosion().await;
    let (weak, asked) = (Arc::downgrade(&session), AtomicBool::new(false));
    let handler = move |_: &mut PacketMessage<ServerboundCustomPayloadPacket>| {
        // They may look up blocks themselves
        if !asked.swap(true, Ordering::AcqRel) {
            assert_eq!(weak.upgrade().unwrap().get_block_at(1, 0, 0), 10);
        }
        Ok(HandlerState::Unhandled)
    };
    let event = define_event(&session, DefineNetworkChannelsState::LoggedIn);
    event.define_packet(&java_channel("test")).serverbound(handler).register().unwrap();
    serve(&session, [((1, 0, 0), 10), ((2, 0, 0), 20), ((3, 0, 0), 30)]);

    let (sender, blocks) = channel();
    session.execute_in_event_loop(move |session| {
        session.send_packet(&LevelSoundEventPacket::default());
        sender.send(session.get_block_at(2, 0, 0)).unwrap();
        assert_eq!(session.take_sent::<LevelSoundEventPacket>().len(), 1, "sent before the lookup");
        let mut both = BlockPositionIterator::from_min_max(2, 0, 0, 3, 0, 0);
        session.get_blocks_at(&mut both).into_iter().for_each(|block| sender.send(block).unwrap());
    });
    let done = tokio::time::timeout(Duration::from_secs(20), settle(&session)).await;
    // Or the test would never end
    session.erosion().close();
    done.expect("the lookup got no answer");
    assert_eq!(blocks.try_iter().collect::<Vec<_>>(), [20, 20, 30]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cancelled_handler_only_loses_its_own_packet() {
    let session = session_with_erosion().await;
    let weak = Arc::downgrade(&session);
    let handler = move |message: &mut PacketMessage<SetTimePacket>| {
        if message.packet().time == 1 {
            let mut blocks = BlockPositionIterator::from_min_max(0, 0, 0, 1, 1, 1);
            weak.upgrade().unwrap().get_blocks_at(&mut blocks);
        }
        Ok(HandlerState::Unhandled)
    };
    let event = define_event(&session, DefineNetworkChannelsState::LoggedIn);
    event.define_packet(&bedrock_channel("test")).clientbound(handler).register().unwrap();
    session.execute_in_event_loop(|session| {
        for time in 1..=3 {
            session.send_packet(&SetTimePacket { time });
        }
    });
    let request = tokio::time::timeout(Duration::from_secs(20), next_requests(&session)).await;
    reply(&session, GeyserboundPacket::BlockLookupFail { transaction_id: 0 });
    request.expect("the request waits for its own handler");
    settle(&session).await;
    let times: Vec<_> = session.take_sent::<SetTimePacket>().iter().map(|packet| packet.time).collect();
    assert_eq!(times, [2, 3]);
}

/// A request that never reaches the server has no answer
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_lookup_ends_if_an_extension_keeps_the_request() {
    let session = session_with_erosion().await;
    let handler = |_: &mut PacketMessage<ServerboundCustomPayloadPacket>| Ok(HandlerState::Handled);
    let event = define_event(&session, DefineNetworkChannelsState::LoggedIn);
    event.define_packet(&java_channel("test")).serverbound(handler).register().unwrap();
    let lookup = spawn(&session, |session| session.get_block_at(0, 0, 0));
    let done = tokio::time::timeout(Duration::from_secs(20), lookup).await;
    session.erosion().close();
    assert_eq!(done.expect("the lookup still waits").unwrap(), None);
}

/// The client hits the block behind the fire
#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn fire_is_put_out() {
    let session = session_with_erosion().await;
    serve(&session, [((8, 63, 8), stone()), ((8, 64, 8), state("fire", &[]).java_id())]);
    let mut packet = PlayerAuthInputPacket::default();
    packet.input_data.insert(PlayerAuthInputData::PerformBlockActions);
    packet.player_actions.push(PlayerBlockActionData {
        action: PlayerActionType::StartBreak,
        block_position: (8, 63, 8),
        face: 1, // Up
    });
    spawn(&session, move |session| session.block_break_handler().handle_player_auth_input_packet(session, &packet))
        .await
        .unwrap();

    let action = |y, sequence| {
        ServerboundPlayerActionPacket::new(PlayerActionStatus::StartedDigging, 8, y, 8, Direction::Up, sequence)
    };
    let sent = session.sent_java_packets.lock().clone();
    let (_, first) = sent.iter().find(|(id, _)| *id == ServerboundPlayerActionPacket::PACKET_ID).unwrap();
    let mut fire = BytesMut::new();
    action(64, 1).encode(&mut fire);
    assert_eq!(*first, fire.freeze());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn answers_find_their_asynchronous_lookup() {
    let session = session_with_erosion().await;
    let (sender, blocks) = channel();
    for x in 0..3 {
        let sender = sender.clone();
        session.get_block_at_async((x, 0, 0), move |_, block| sender.send((x, block)).unwrap());
    }
    let ids = requests(&session).into_iter().map(|request| match request {
        BackendboundPacket::BlockRequest { transaction_id, position } => (transaction_id, position.0),
        other => panic!("{other:?}"),
    });
    assert_eq!(ids.collect::<Vec<_>>(), [(1, 0), (2, 1), (3, 2)]);

    reply(&session, GeyserboundPacket::BlockId { transaction_id: 3, block_id: 30 });
    // The ID is one higher here, so this is the first lookup
    reply(&session, GeyserboundPacket::BlockLookupFail { transaction_id: 2 });
    // Answers that nobody waits for
    reply(&session, GeyserboundPacket::BlockId { transaction_id: 3, block_id: 31 });
    reply(&session, GeyserboundPacket::BlockId { transaction_id: 77, block_id: 5 });
    settle(&session).await;
    assert_eq!(blocks.try_iter().collect::<Vec<_>>(), [(2, 30), (0, 0)]);

    // The last one is cancelled
    session.erosion().close();
    reply(&session, GeyserboundPacket::BlockId { transaction_id: 2, block_id: 20 });
    settle(&session).await;
    assert_eq!(blocks.try_iter().count(), 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn failed_lookups_give_air_or_cancel_the_task() {
    let session = session_with_erosion().await;
    let single = spawn(&session, |session| session.get_block_at(0, 0, 0));
    next_requests(&session).await;
    reply(&session, GeyserboundPacket::BlockLookupFail { transaction_id: 1 });
    assert_eq!(single.await.unwrap(), Some(0));

    let batch = spawn(&session, |session| {
        session.get_blocks_at(&mut BlockPositionIterator::from_min_max(0, 0, 0, 1, 1, 1))
    });
    next_requests(&session).await;
    reply(&session, GeyserboundPacket::BlockLookupFail { transaction_id: 0 });
    assert_eq!(batch.await.unwrap(), None);
}

#[tokio::test]
async fn picked_blocks_reach_who_waits_for_them() {
    let session = session_with_erosion().await;
    let handler = session.erosion().active().unwrap();
    let components = vec![(3, Bytes::from_static(&[1, 2]))];
    // Nobody waits yet
    reply(&session, GeyserboundPacket::PickBlock(vec![]));

    let (sender, picked) = channel();
    handler.set_pick_block_lookup(sender);
    handler.send(&session, &BackendboundPacket::PickBlock((1, 2, 3)));
    assert_eq!(requests(&session), [BackendboundPacket::PickBlock((1, 2, 3))]);
    reply(&session, GeyserboundPacket::PickBlock(components.clone()));
    assert_eq!(picked.try_recv(), Ok(components));

    session.erosion().close();
    assert!(picked.recv().is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn closing_cancels_what_waits() {
    let session = session_with_erosion().await;
    let went_on = Arc::new(AtomicBool::new(false));
    let lookup = spawn(&session, {
        let went_on = went_on.clone();
        move |session| {
            session.get_block_at(0, 0, 0);
            went_on.store(true, Ordering::Release);
        }
    });
    next_requests(&session).await;
    // Extensions disconnect players this way
    SessionConnection::new(session.clone()).disconnect("Bye");
    assert!(session.is_closed());
    assert_eq!(lookup.await.unwrap(), None);
    assert!(!went_on.load(Ordering::Acquire));

    // Nothing starts to wait any more
    assert_eq!(spawn(&session, |session| session.get_block_at(0, 0, 0)).await.unwrap(), None);
    assert!(requests(&session).is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn a_cancelled_packet_of_the_client_does_not_end_the_session() {
    let session = session_with_erosion().await;
    let names = Arc::new(Mutex::new(vec![]));
    let packet = |name: &'static str, looks_up: bool| {
        let names = names.clone();
        session.execute_in_event_loop(move |session| {
            translate(session, name, || {
                if looks_up {
                    session.get_block_at(0, 0, 0);
                }
                names.lock().push(name);
            });
        });
    };
    packet("cancelled", true);
    packet("the next one", false);
    next_requests(&session).await;
    session.erosion().reset();
    settle(&session).await;
    assert_eq!(*names.lock(), ["the next one"]);
    assert!(!session.is_closed());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn the_last_words_of_the_server_are_heard() {
    let session = session_with_erosion().await;
    let game = Arc::new(JavaPacketHandler::new(session.clone()));
    // Waits for an answer that never comes
    handle_game_packet(&session, &game, piston_event(1)).await;
    next_requests(&session).await;
    let cookie = ClientboundStoreCookiePacket { key: "minecraft:a".into(), value: vec![1] };
    handle_game_packet(&session, &game, raw(&cookie)).await;
    assert!(session.cookies().is_empty());

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (downstream, _reader) = DownstreamSession::connect(listener.local_addr().unwrap(), None).await.unwrap();
    session.set_downstream(downstream.clone());
    session.set_logged_in(true);
    let goodbye = ClientboundDisconnectPacket { reason: r#"{"text":"Sleep well"}"#.into() };
    let leaving = handle_game_packet(&session, &game, raw(&goodbye));
    tokio::time::timeout(Duration::from_secs(10), leaving).await.unwrap();
    assert_eq!(session.cookies().len(), 1);
    assert!(session.is_closed() && downstream.is_closed());
    let kicks = session.take_sent::<bedrock_protocol_rs::packet::DisconnectPacket>();
    assert_eq!(kicks[0].kick_message, "Sleep well");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn the_time_goes_on_if_a_tick_is_cancelled() {
    let session = session_with_erosion().await;
    // A piston which is done, so the tick has to look up which blocks it moved
    let mut piston = crate::session::cache::PistonState::new(
        (6, 64, 8),
        crate::level::physics::Direction::East,
        false,
        true,
    );
    piston.attached_blocks.insert((20, 64, 8), stone());
    piston.placed_final_blocks = false;
    session.piston_cache().write().set_piston((6, 64, 8), piston);

    let ticks = session.ticks();
    let tick = spawn(&session, |session| session.tick());
    next_requests(&session).await;
    session.erosion().reset();
    // The tick itself is not cancelled
    assert_eq!(tick.await.unwrap(), Some(()));
    assert_eq!(session.ticks(), ticks + 1);
}

/// Other threads may need the locks of a thread that waits. With one worker nothing could receive
/// the answer if they blocked it.
#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn waiting_threads_do_not_keep_the_answer_away() {
    let session = session_with_erosion().await;
    let waiting = spawn(&session, |session| {
        let _lock = session.piston_cache().write();
        session.get_block_at(1, 2, 3)
    });
    let request = next_requests(&session).await;
    let others: Vec<_> = (0..4)
        .map(|_| spawn(&session, |session| session.piston_cache().read().has_active_pistons()))
        .collect();
    tokio::time::sleep(Duration::from_millis(20)).await;
    // The answer comes from a task, like the packets of the server
    let server = tokio::spawn({
        let session = session.clone();
        async move { reply(&session, GeyserboundPacket::BlockId { transaction_id: 0, block_id: 8 }) }
    });
    let answer = tokio::time::timeout(Duration::from_secs(10), waiting).await;
    assert_eq!(answer.unwrap().unwrap(), Some(8), "after {request:?}");
    server.await.unwrap();
    for other in others {
        assert_eq!(other.await.unwrap(), Some(false));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn packets_wait_for_each_other_but_the_network_goes_on() {
    let session = session_with_erosion().await;
    let game = Arc::new(JavaPacketHandler::new(session.clone()));
    // Asks which block the piston is
    handle_game_packet(&session, &game, piston_event(1)).await;
    let asks_for_piston = BackendboundPacket::BlockRequest { transaction_id: 0, position: (6, 64, 8) };
    assert_eq!(next_requests(&session).await, [asks_for_piston]);

    // Without an answer the next packets wait too, except for those of the connection
    handle_game_packet(&session, &game, raw(&ClientboundChunkBatchFinishedPacket { batch_size: 1 })).await;
    assert_eq!(session.sent_java_packets.lock().len(), 1);
    session.execute_in_event_loop(|session| session.set_world_name("the next packet".into()));
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert_ne!(session.world_name(), "the next packet");

    // The server stops to answer
    handle_game_packet(&session, &game, raw(&ClientboundStartConfigurationPacket)).await;
    assert!(!session.erosion().is_active());
    assert_eq!(session.world_name(), "the next packet");
    assert!(!session.piston_cache().read().has_active_pistons());

    // The next server can have Erosion too
    reply(&session, HANDSHAKE);
    assert!(session.erosion().is_active());
}

/// What the server sends before it answers. With one megabyte each, so that few of them are a lot.
async fn send_large_packets(session: &GeyserSession, game: &Arc<JavaPacketHandler>, count: usize) {
    for _ in 0..count {
        let id = raw(&ClientboundSystemChatPacket { content: "\"\"".to_owned(), overlay: false }).id;
        handle_game_packet(session, game, RawPacket::new(id, vec![0; 1024 * 1024].into())).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_answer_can_come_after_more_than_may_wait() {
    let session = session_with_erosion().await;
    let game = Arc::new(JavaPacketHandler::new(session.clone()));
    handle_game_packet(&session, &game, piston_event(1)).await;
    next_requests(&session).await;
    let sending = send_large_packets(&session, &game, 7);
    tokio::time::timeout(Duration::from_secs(5), sending).await.expect("the answer is never read");
    assert!(!session.is_closed());
    reply(&session, GeyserboundPacket::BlockId { transaction_id: 0, block_id: 0 });
    // The piston can have more questions
    serve(&session, []);
    tokio::time::timeout(Duration::from_secs(5), settle(&session)).await.expect("nobody got the answer");
    assert!(!session.is_closed());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn packets_of_erosion_wait_as_the_bytes_they_are() {
    let session = session_with_erosion().await;
    let (go_on, blocked) = channel::<()>();
    session.execute_in_event_loop(move |_| _ = blocked.recv());
    // Many empty compounds, which take far more memory once they are read
    let list = nbtx::Value::List(vec![nbtx::Value::Compound(Default::default()); 300_000]);
    let packet = GeyserboundPacket::BlockEntity(Value::Compound([("a".to_owned(), list)].into())).encode();
    for count in 1..=4 {
        receive(&session, packet.clone());
        let waiting = session.event_loop().waiting_bytes();
        assert!((packet.len() * count..packet.len() * count + 2000).contains(&waiting), "{waiting}");
    }
    let waiting = tokio::time::timeout(Duration::from_millis(20), session.wait_for_room()).await;
    assert!(waiting.is_err(), "the server can go on");
    // The answers don't wait for them
    reply(&session, HANDSHAKE);
    assert!(matches!(requests(&session)[..], [BackendboundPacket::Initialize { .. }]));
    go_on.send(()).unwrap();
    session.wait_for_room().await;
    settle(&session).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_configuration_goes_on_while_somebody_waits_for_an_answer() {
    use crate::session::event_loop::AnswersFrom;

    let session = session_with_erosion().await;
    let lookup = spawn(&session, |session| session.get_block_at(1, 2, 3));
    next_requests(&session).await;
    // The connection waits like this after every packet of the configuration, and the answer is the next one
    let waiting = session.wait_until_done(AnswersFrom::Server);
    tokio::time::timeout(Duration::from_secs(5), waiting).await.expect("the answer is never read");
    reply(&session, GeyserboundPacket::BlockId { transaction_id: 0, block_id: 8 });
    assert_eq!(lookup.await.unwrap(), Some(8));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_server_that_never_answers_cannot_fill_the_memory() {
    let session = session_with_erosion().await;
    let game = Arc::new(JavaPacketHandler::new(session.clone()));
    handle_game_packet(&session, &game, piston_event(1)).await;
    next_requests(&session).await;
    send_large_packets(&session, &game, 11).await;
    assert!(!session.is_closed());
    send_large_packets(&session, &game, 2).await;
    assert!(session.is_closed());
    // The lookup ends as well, and with it everything that waited for it
    tokio::time::timeout(Duration::from_secs(5), settle(&session)).await.expect("the lookup still waits");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn another_handshake_starts_again() {
    let session = session_with_erosion().await;
    let old = spawn(&session, |session| session.get_block_at(0, 0, 0));
    next_requests(&session).await;
    reply(&session, HANDSHAKE);
    assert_eq!(old.await.unwrap(), None);
    assert!(matches!(requests(&session)[..], [BackendboundPacket::Initialize { .. }]));

    serve(&session, [((0, 0, 0), 9)]);
    assert_eq!(spawn(&session, |session| session.get_block_at(0, 0, 0)).await.unwrap(), Some(9));
    session.disconnect("Bye");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn the_server_moves_pistons() {
    let session = session_with_erosion().await;
    let obsidian = state("obsidian", &[]).java_id();
    serve(&session, [((6, 64, 8), sticky_piston())]);
    let event = |is_extend, attached_blocks| {
        GeyserboundPacket::PistonEvent(PistonEvent {
            block_id: sticky_piston(),
            position: (6, 64, 8),
            is_extend,
            is_sticky: true,
            attached_blocks,
        })
    };
    let piston = || session.piston_cache().read().get_piston(&(6, 64, 8)).cloned().unwrap();

    reply(&session, event(true, vec![((7, 64, 12), stone()), ((7, 65, 12), obsidian)]));
    settle(&session).await;
    let pushing = piston();
    assert_eq!((pushing.action, pushing.sticky), (PistonAction::Pushing, true));
    // Obsidian can't be moved
    assert_eq!(pushing.attached_blocks, HashMap::from([((7, 64, 12), stone())]));
    assert_eq!((pushing.progress, pushing.get_movement()), (0.0, (1, 0, 0)));
    let tags: Vec<_> = session.take_sent::<BlockEntityDataPacket>();
    // The int array [7, 64, 12]
    let attached_blocks = [&[11, 14], &b"AttachedBlocks"[..], &[6, 14, 0x80, 1, 24]].concat();
    let tag = &tags.last().unwrap().data;
    assert!(tag.windows(attached_blocks.len()).any(|it| it == attached_blocks), "{tag:?}");

    // The same action again is not ignored, Paper sends events that are empty at first
    reply(&session, event(false, vec![]));
    reply(&session, event(false, vec![((8, 64, 12), stone())]));
    settle(&session).await;
    let pulling = piston();
    assert_eq!(pulling.action, PistonAction::Pulling);
    assert_eq!(pulling.attached_blocks, HashMap::from([((8, 64, 12), stone())]));
    // The server already removed the head, but the client still shows it
    let updates = session.take_sent::<UpdateBlockPacket>();
    assert!(updates.iter().any(|it| (it.block_position_x, it.block_position_z) == (7, 8)));
    session.disconnect("Bye");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn block_events_of_pistons_only_count_if_nothing_is_pulled() {
    let game_with = |blocks: Vec<(BlockPos, i32)>| async move {
        let session = session_with_erosion().await;
        serve(&session, blocks.into_iter().collect::<HashMap<_, _>>());
        (Arc::new(JavaPacketHandler::new(session.clone())), session)
    };
    let action = |session: &GeyserSession| {
        let cache = session.piston_cache().read();
        let piston = cache.get_piston(&(6, 64, 8))?;
        Some((piston.action, piston.sticky, piston.attached_blocks.len()))
    };
    let piston = ((6, 64, 8), sticky_piston());

    let (game, session) = game_with(vec![piston]).await;
    // The server sends its own event for this
    handle_game_packet(&session, &game, piston_event(0)).await;
    settle(&session).await;
    assert_eq!(action(&session), None);
    handle_game_packet(&session, &game, piston_event(1)).await;
    settle(&session).await;
    assert_eq!(action(&session), Some((PistonAction::Pulling, true, 0)));
    session.disconnect("Bye");

    // Here it pulled the stone
    let (game, session) = game_with(vec![piston, ((7, 64, 8), stone())]).await;
    handle_game_packet(&session, &game, piston_event(1)).await;
    settle(&session).await;
    assert_eq!(action(&session), None);
    handle_game_packet(&session, &game, piston_event(2)).await;
    settle(&session).await;
    assert_eq!(action(&session), Some((PistonAction::CancelledMidPush, true, 0)));
    session.disconnect("Bye");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn the_server_tells_when_a_block_was_placed() {
    let session = session_with_erosion().await;
    let game = Arc::new(JavaPacketHandler::new(session.clone()));
    session.set_last_block_place_position(Some((8, 64, 9)));
    session.set_last_block_placed_item_id(Some(1));

    // This is no longer a reason to play the sound
    let mut update = BytesMut::new();
    update.put_i64(geyserite_protocol_java::packets::BlockPos::new(8, 64, 9).to_packed());
    update.put_u8(stone() as u8);
    let registry = MINECRAFT_CODEC.get_registry(ProtocolState::Game).unwrap();
    let id = registry.get_clientbound_id::<ClientboundBlockUpdatePacket>().unwrap();
    handle_game_packet(&session, &game, RawPacket::new(id, update.freeze())).await;
    settle(&session).await;
    assert!(session.take_sent::<LevelSoundEventPacket>().is_empty());
    assert!(session.last_block_place_position().is_some());
    assert!(requests(&session).is_empty());

    reply(&session, GeyserboundPacket::BlockPlace { position: (8, 64, 9), block_id: stone() });
    settle(&session).await;
    let sounds = session.take_sent::<LevelSoundEventPacket>();
    let [sound] = &sounds[..] else { panic!("{sounds:?}") };
    assert_eq!(sound.sound, bedrock_protocol_rs::packet::sound_events::PLACE);
    assert_eq!((sound.position.x, sound.position.y, sound.position.z), (8.0, 64.0, 9.0));
    assert_eq!((sound.identifier.as_str(), sound.baby_sound), (":", false));
    assert_eq!(sound.extra_data, session.bedrock_block_id(stone()) as i32);
    assert_eq!(session.last_block_place_position(), None);
    assert_eq!(session.last_block_placed_item_id(), None);
}

#[tokio::test]
async fn the_server_sends_block_entities_of_bedrock() {
    let session = session_with_erosion().await;
    let lectern = Value::Compound(HashMap::from([
        ("id".to_string(), Value::String("Lectern".into())),
        ("x".to_string(), Value::Int(1)),
        ("y".to_string(), Value::Int(65)),
        ("z".to_string(), Value::Int(-3)),
    ]));
    reply(&session, GeyserboundPacket::BlockEntity(lectern.clone()));
    settle(&session).await;
    let sent = session.take_sent::<BlockEntityDataPacket>();
    let [packet] = &sent[..] else { panic!("{sent:?}") };
    let position = &packet.block_position;
    assert_eq!((position.x, position.y as i32, position.z), (1, 65, -3));
    assert_eq!(nbtx::from_net_bytes::<Value, _>(&mut &packet.data[..]).unwrap(), lectern);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn the_player_and_vehicles_collide_with_the_blocks_of_the_server() {
    use crate::level::physics::{BoundingBox, CollisionManager};

    let session = session_with_erosion().await;
    serve(&session, [((8, 63, 8), stone())]);
    let falling = spawn(&session, |session| {
        let player = BoundingBox::new(8.5, 65.4, 8.5, 0.6, 1.8, 0.6);
        CollisionManager::correct_movement(session, (0.0, -2.0, 0.0), &player, false, 0.6, true, false)
    });
    let (_, y, _) = falling.await.unwrap().unwrap();
    assert!((y + 0.5).abs() < 1e-4, "{y}");
    let corrected = spawn(&session, |session| {
        session.collision_manager().correct_player_position(session);
    });
    assert_eq!(corrected.await.unwrap(), Some(()));
    session.disconnect("Bye");
}

mod unix_socket {
    use super::*;

    async fn read(socket: &mut tokio::net::UnixStream) -> BackendboundPacket {
        // All requests here are shorter than 128 bytes
        let mut packet = vec![0; socket.read_u8().await.unwrap().into()];
        socket.read_exact(&mut packet).await.unwrap();
        BackendboundPacket::decode(packet.into()).unwrap()
    }

    async fn write(socket: &mut tokio::net::UnixStream, packet: GeyserboundPacket) {
        let packet = packet.encode();
        socket.write_all(&[&[packet.len() as u8], &packet[..]].concat()).await.unwrap();
    }

    fn handshake(path: &std::path::Path) -> GeyserboundPacket {
        let path = path.to_str().unwrap().to_string();
        let transport = TransportType::UnixDomain(path);
        GeyserboundPacket::Handshake { version: 0, transport, capabilities: vec![] }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn the_packets_go_over_the_socket() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("socket");
        let listener = UnixListener::bind(&path).unwrap();
        let session = session().await;
        reply(&session, handshake(&path));
        assert!(session.erosion().is_active());
        let (mut socket, _) = listener.accept().await.unwrap();
        let initialize = read(&mut socket).await;
        assert!(matches!(initialize, BackendboundPacket::Initialize { uuid: PLAYER, .. }));

        let lookup = spawn(&session, |session| session.get_block_at(4, 5, 6));
        let request = BackendboundPacket::BlockRequest { transaction_id: 0, position: (4, 5, 6) };
        assert_eq!(read(&mut socket).await, request);
        // A broken packet doesn't stop the others
        socket.write_all(&[2, 99, 0]).await.unwrap();
        write(&mut socket, GeyserboundPacket::BlockId { transaction_id: 0, block_id: 13 }).await;
        assert_eq!(lookup.await.unwrap(), Some(13));
        // Nothing went over the connection to the server
        assert!(session.sent_java_packets.lock().is_empty());

        session.disconnect("Bye");
        assert_eq!(socket.read(&mut [0]).await.unwrap(), 0);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn nobody_waits_for_a_socket_that_ended() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("socket");
        let listener = UnixListener::bind(&path).unwrap();
        let session = session().await;
        reply(&session, handshake(&path));
        let (mut socket, _) = listener.accept().await.unwrap();
        read(&mut socket).await;
        let lookup = spawn(&session, |session| session.get_block_at(4, 5, 6));
        read(&mut socket).await;
        drop(socket);
        assert_eq!(lookup.await.unwrap(), None);
    }

    #[tokio::test]
    async fn without_a_socket_the_chunk_cache_stays() {
        let session = session().await;
        reply(&session, handshake(std::path::Path::new("/does/not/exist")));
        assert!(!session.erosion().is_active());
        assert_eq!(session.get_block_at(8, 63, 8), stone());
    }
}
