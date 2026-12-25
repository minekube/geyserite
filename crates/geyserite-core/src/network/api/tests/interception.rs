//! Ported from: org/geysermc/geyser/network/PacketInterceptionTest.java

use bedrock_protocol_rs::packet::{AnimatePacket, SetEntityMotionPacket, SetTimePacket, VersionedPacket};
use bedrock_protocol_rs::types::VarIntRead;
use bytes::{Bytes, BytesMut};
use geyserite_api::network::message::{DataType, PacketMessage, LONG, VAR_INT};
use geyserite_api::{GeyserConnection, MessageDirection, PacketChannel, PacketData, ProtocolState};
use geyserite_protocol_java::minecraft_codec::MINECRAFT_CODEC;
use geyserite_protocol_java::packets::serverbound::ServerboundKeepAlivePacket;
use geyserite_protocol_java::MinecraftPacket;
use parking_lot::Mutex;

use super::*;
use crate::network::api::{any_bedrock_channel, any_java_channel, bedrock_channel, java_channel};
use crate::session::lifecycle::SessionConnection;

/// A message that is only a number
struct Number<D: DataType>(D, D::Value);

impl<D: DataType<Value: Send> + Send + 'static> Message for Number<D> {
    fn encode(&self, buffer: &mut ByteBufMessageBuffer) -> Result<(), BoxError> {
        buffer.write(&self.0, &self.1);
        Ok(())
    }
}

/// Counts the packets from the client and from us to the server
fn count<P: Send + 'static>(session: &Arc<GeyserSession>, channel: &PacketChannel<P>, result: HandlerState) -> Counter {
    let counter = Counter::default();
    event(session).define_packet(channel).serverbound(counter.handler(result)).register().unwrap();
    counter
}

fn replace<P: Send + 'static>(
    session: &Arc<GeyserSession>,
    channel: &PacketChannel<P>,
    change: impl Fn(&P) -> P + Send + Sync + 'static,
) {
    let replace = move |message: &mut PacketMessage<P>, _| Ok(message.replace(change(message.packet())));
    event(session).define_packet(channel).bidirectional(replace).register().unwrap();
}

fn change_raw<D: DataType<Value: Copy + Send> + Copy + Send + Sync + 'static>(
    session: &Arc<GeyserSession>,
    channel: &NetworkChannel,
    data_type: D,
    change: fn(D::Value) -> D::Value,
) {
    event(session)
        .define(channel, move |buffer| Ok(Number(data_type, buffer.read(&data_type)?)))
        .bidirectional(move |message, _| {
            message.1 = change(message.1);
            Ok(HandlerState::Modified)
        })
        .register()
        .unwrap();
}

fn body<P: VersionedPacket>(session: &GeyserSession, packet: &P) -> Bytes {
    let mut data = BytesMut::new();
    packet.serialize(&mut data, session.protocol_version()).unwrap();
    data.freeze()
}

/// What is left of a packet of the client
fn receive<P: VersionedPacket>(session: &GeyserSession, packet: &P) -> Option<(u32, Bytes)> {
    session.bedrock_packet_received(P::packet_id(), body(session, packet))
}

fn keep_alive_id() -> i32 {
    let packets = MINECRAFT_CODEC.get_registry(geyserite_protocol_java::ProtocolState::Game).unwrap();
    packets.get_serverbound_id::<ServerboundKeepAlivePacket>().unwrap()
}

/// The ids of the keep alive packets that were sent to the server
fn sent_keep_alives(session: &GeyserSession) -> Vec<i64> {
    let sent = std::mem::take(&mut *session.sent_java_packets.lock());
    let read = |(id, mut data): (i32, Bytes)| {
        assert_eq!(id, keep_alive_id());
        ServerboundKeepAlivePacket::deserialize(&mut data).unwrap().id
    };
    sent.into_iter().map(read).collect()
}

#[tokio::test]
async fn a_bedrock_packet_goes_to_each_of_its_channels_once() {
    let session = GeyserSession::shared_for_test().await;
    let first = count(&session, &bedrock_channel::<AnimatePacket>("first"), HandlerState::Unhandled);
    let second = count(&session, &bedrock_channel::<AnimatePacket>("second"), HandlerState::Unhandled);
    let java = count(&session, &any_java_channel("java"), HandlerState::Unhandled);
    let other = count(&session, &bedrock_channel::<SetTimePacket>("other"), HandlerState::Unhandled);

    let animate = AnimatePacket { runtime_entity_id: 7, ..Default::default() };
    assert_eq!(receive(&session, &animate), Some((AnimatePacket::packet_id(), body(&session, &animate))));
    assert_eq!([&first, &second, &java, &other].map(Counter::count), [1, 1, 0, 0]);

    // These handlers are only for packets of the client
    session.send_packet(&animate);
    assert_eq!(session.take_sent::<AnimatePacket>().len(), 1);
    assert_eq!(first.count(), 1);
}

#[tokio::test]
async fn a_handled_packet_isnt_forwarded() {
    let session = GeyserSession::shared_for_test().await;
    let first = count(&session, &bedrock_channel::<AnimatePacket>("first"), HandlerState::Handled);
    let second = count(&session, &bedrock_channel::<AnimatePacket>("second"), HandlerState::Unhandled);
    let all = count(&session, &any_bedrock_channel("all"), HandlerState::Unhandled);
    assert_eq!(receive(&session, &AnimatePacket::default()), None);
    assert_eq!([first, second, all].map(|counter| counter.count()), [1, 0, 0]);
}

#[tokio::test]
async fn a_java_packet_only_goes_to_java_channels() {
    let session = GeyserSession::shared_for_test().await;
    let java = count(&session, &java_channel::<ServerboundKeepAlivePacket>("java"), HandlerState::Unhandled);
    let bedrock = count(&session, &any_bedrock_channel("bedrock"), HandlerState::Unhandled);
    session.send_java_packet(&ServerboundKeepAlivePacket::new(1));
    assert_eq!(sent_keep_alives(&session), [1]);
    assert_eq!((java.count(), bedrock.count()), (1, 0));
}

#[tokio::test]
async fn a_raw_java_packet_only_goes_to_channels_of_its_state() {
    let session = GeyserSession::shared_for_test().await;
    let channel = |state| NetworkChannel::raw_java::<Number<LONG>>("raw", state, keep_alive_id());
    let [game, configuration] = [ProtocolState::Game, ProtocolState::Configuration].map(|state| {
        let counter = Counter::default();
        let builder = event(&session).define(&channel(state), |buffer| Ok(Number(LONG, buffer.read(&LONG)?)));
        builder.serverbound(counter.handler(HandlerState::Unhandled)).register().unwrap();
        counter
    });
    session.send_java_packet(&ServerboundKeepAlivePacket::new(1));
    assert_eq!(sent_keep_alives(&session), [1]);
    assert_eq!((game.count(), configuration.count()), (1, 0));
}

#[tokio::test]
async fn extensions_share_one_pipeline() {
    let session = GeyserSession::shared_for_test().await;
    let order = Arc::new(Mutex::new(Vec::new()));
    let define = |extension: &'static str| {
        let order = order.clone();
        event(&session).define_packet(&bedrock_channel::<AnimatePacket>(extension)).serverbound(move |_| {
            order.lock().push(extension);
            Ok(HandlerState::Unhandled)
        })
    };
    // The handler of x isn't registered yet
    assert_eq!(define("y").after("x:audit").register().unwrap(), "y:AnimatePacket#0");
    assert_eq!(define("x").tag("audit").register().unwrap(), "x:audit");
    assert!(receive(&session, &AnimatePacket::default()).is_some());
    assert_eq!(*order.lock(), ["x", "y"]);
}

#[tokio::test]
async fn a_changed_raw_bedrock_packet_is_forwarded() {
    let session = GeyserSession::shared_for_test().await;
    let channel = NetworkChannel::raw_bedrock::<Number<VAR_INT>>("raw", SetTimePacket::packet_id());
    change_raw(&session, &channel, VAR_INT, |value| value + 1);
    change_raw(&session, &channel, VAR_INT, |value| value * 10);

    let packet = SetTimePacket { time: 5 };
    let (id, mut data) = receive(&session, &packet).unwrap();
    assert_eq!((id, data.read_var_int().unwrap()), (SetTimePacket::packet_id(), 60));
    session.send_packet(&packet);
    assert_eq!(session.take_sent::<SetTimePacket>()[0].time, 60);
}

#[tokio::test]
async fn a_raw_packet_that_nobody_can_read_is_sent() {
    let session = GeyserSession::shared_for_test().await;
    let id = SetEntityMotionPacket::packet_id();
    let channel = NetworkChannel::raw_bedrock::<Number<VAR_INT>>("raw", id);
    let connection = SessionConnection::new(session.clone());
    connection.network().send(&channel, &Number(VAR_INT, 5), MessageDirection::Clientbound, &[]).unwrap();
    assert_eq!(*session.sent_packets.lock(), [Bytes::from(vec![id as u8, 10])]);
}

#[tokio::test]
async fn a_changed_raw_java_packet_is_forwarded() {
    let session = GeyserSession::shared_for_test().await;
    let channel = NetworkChannel::raw_java::<Number<LONG>>("raw", ProtocolState::Game, keep_alive_id());
    change_raw(&session, &channel, LONG, |value| value + 1);
    session.send_java_packet(&ServerboundKeepAlivePacket::new(5));
    assert_eq!(sent_keep_alives(&session), [6]);
}

#[tokio::test]
async fn a_replaced_packet_goes_to_the_next_handlers() {
    let session = GeyserSession::shared_for_test().await;
    let keep_alive = java_channel::<ServerboundKeepAlivePacket>("java");
    replace(&session, &keep_alive, |packet| ServerboundKeepAlivePacket::new(packet.id + 1));
    replace(&session, &keep_alive, |packet| ServerboundKeepAlivePacket::new(packet.id * 10));
    session.send_java_packet(&ServerboundKeepAlivePacket::new(5));
    assert_eq!(sent_keep_alives(&session), [60]);

    let replacement = PacketData { id: SetTimePacket::packet_id() as i32, data: Bytes::from_static(&[14]) };
    let replaced = replacement.clone();
    replace(&session, &any_bedrock_channel("all"), move |_| replaced.clone());
    let old = count(&session, &bedrock_channel::<AnimatePacket>("old"), HandlerState::Unhandled);
    let next = count(&session, &bedrock_channel::<SetTimePacket>("next"), HandlerState::Unhandled);
    let received = receive(&session, &AnimatePacket::default());
    assert_eq!(received, Some((SetTimePacket::packet_id(), replacement.data)));
    assert_eq!((old.count(), next.count()), (0, 1));
}

#[tokio::test]
async fn a_change_counts_whatever_the_handler_says() {
    let session = GeyserSession::shared_for_test().await;
    let change = |message: &mut PacketMessage<ServerboundKeepAlivePacket>| {
        message.packet_mut().id = 6;
        Ok(HandlerState::Unhandled)
    };
    event(&session).define_packet(&java_channel("test")).serverbound(change).register().unwrap();
    session.send_java_packet(&ServerboundKeepAlivePacket::new(5));
    assert_eq!(sent_keep_alives(&session), [6]);
}

#[test]
fn channels_are_equal_if_they_are_for_the_same_packets() {
    let raw_java = |state, id| NetworkChannel::raw_java::<XuidMessage>("a", state, id);
    let raw_bedrock = |id| NetworkChannel::raw_bedrock::<XuidMessage>("a", id);
    let (java, bedrock) = (any_java_channel("a"), any_bedrock_channel("a"));
    assert_ne!(*java, *bedrock);
    assert_ne!(raw_bedrock(1), raw_bedrock(2));
    assert_ne!(raw_java(ProtocolState::Game, 1), raw_java(ProtocolState::Configuration, 1));
    assert_ne!(*bedrock, raw_bedrock(1));
    assert_eq!(raw_bedrock(1), NetworkChannel::raw_bedrock::<()>("b", 1));
    assert_eq!(*bedrock_channel::<AnimatePacket>("a"), *bedrock_channel::<AnimatePacket>("b"));
    assert_eq!(xuid_channel(), NetworkChannel::of::<()>("geyser_test", "xuid").unwrap());
}
