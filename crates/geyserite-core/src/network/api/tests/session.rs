//! What extensions see and send in a session

use bedrock_protocol_rs::network::Connection;
use bedrock_protocol_rs::packet::{ScoreInfo, SetScorePacket, SetTimePacket, VersionedPacket};
use bytes::Bytes;
use geyserite_api::{GeyserConnection, MessageDirection, PacketFlag, ProtocolState};
use geyserite_protocol_java::packets::clientbound::ClientboundKeepAlivePacket;
use geyserite_protocol_java::packets::serverbound::{ServerboundCustomPayloadPacket, ServerboundKeepAlivePacket};
use geyserite_protocol_java::MinecraftPacket;

use super::*;
use crate::network::api::{bedrock_channel, java_channel};
use crate::session::lifecycle::SessionConnection;
use crate::session::listener_for_test;

/// The plugin messages that were sent to the server
fn plugin_messages(session: &GeyserSession) -> Vec<(String, Vec<u8>)> {
    let sent = std::mem::take(&mut *session.sent_java_packets.lock());
    let messages = sent.into_iter().map(|(id, mut data)| {
        assert_eq!(id, ServerboundCustomPayloadPacket::PACKET_ID);
        ServerboundCustomPayloadPacket::deserialize(&mut data).unwrap()
    });
    messages.map(|message| (message.channel, message.data)).collect()
}

#[tokio::test]
async fn plugin_messages_go_to_the_server() {
    let session = GeyserSession::shared_for_test().await;
    session.register_plugin_channels();
    assert!(plugin_messages(&session).is_empty());

    define_xuid(&session).clientbound(|_| Ok(HandlerState::Unhandled)).register().unwrap();
    let other = NetworkChannel::of::<XuidMessage>("other", "channel").unwrap();
    for _ in 0..2 {
        let builder = event(&session).define(&other, XuidMessage::read);
        builder.clientbound(|_| Ok(HandlerState::Unhandled)).register().unwrap();
    }
    let packets = event(&session).define_packet(&bedrock_channel::<SetTimePacket>("packets"));
    packets.clientbound(|_| Ok(HandlerState::Unhandled)).register().unwrap();
    session.register_plugin_channels();
    let channels = b"geyser_test:xuid\0other:channel".to_vec();
    assert_eq!(plugin_messages(&session), [("minecraft:register".to_owned(), channels)]);

    let connection = SessionConnection::new(session.clone());
    assert_eq!(connection.network().registered_channels().len(), 3);
    assert_eq!(connection.network().java_state().outbound, ProtocolState::Game);
    let message = XuidMessage { xuid: "a".into() };
    connection.network().send(&other, &message, MessageDirection::Serverbound, &[]).unwrap();
    assert_eq!(plugin_messages(&session), [("other:channel".to_owned(), payload("a"))]);
}

#[tokio::test]
async fn sent_packets_pass_the_handlers() {
    let session = GeyserSession::shared_for_test().await;
    let connection = SessionConnection::new(session.clone());
    let network = connection.network();
    let time = bedrock_channel::<SetTimePacket>("test");
    let add_one = event(&session).define_packet(&time).clientbound(|message| {
        message.packet_mut().time += 1;
        Ok(HandlerState::Modified)
    });
    add_one.register().unwrap();
    network.send_packet(&time, &SetTimePacket { time: 1 }, MessageDirection::Clientbound, &[]).unwrap();
    assert_eq!(session.take_sent::<SetTimePacket>()[0].time, 2);

    let keep_alive = java_channel::<ServerboundKeepAlivePacket>("test");
    let refuse = event(&session).define_packet(&keep_alive).serverbound(|_| Err("no".into()));
    refuse.register().unwrap();
    let packet = ServerboundKeepAlivePacket::new(1);
    let error = network.send_packet(&keep_alive, &packet, MessageDirection::Serverbound, &[]).unwrap_err();
    assert_eq!(error.responsible(), Some("test"));
    session.send_java_packet(&packet);
    assert!(session.sent_java_packets.lock().is_empty());
    assert!(!session.is_closed());

    // The server has no such packet
    let error = network.send_packet(&keep_alive, &packet, MessageDirection::Clientbound, &[]).unwrap_err();
    assert!(error.to_string().contains("there is no clientbound"), "{error}");
}

/// 26.40 to 26.43 share their protocol number with 26.44, but not the format of a removed score
#[tokio::test]
async fn removed_scores_pass_the_handlers_in_every_version() {
    for (protocol, game_version) in [(2168, "1.26.40"), (2168, "1.26.43"), (2168, "1.26.44"), (2169, "1.26.45")] {
        let session = GeyserSession::shared_for_test().await;
        session.upstream().write().set_protocol_version(protocol);
        session.upstream().write().update_codec(game_version);
        let rename = event(&session).define_packet(&bedrock_channel::<SetScorePacket>("test")).clientbound(|message| {
            message.packet_mut().infos[0].objective_id.push('2');
            Ok(HandlerState::Modified)
        });
        rename.register().unwrap();
        session.send_packet(&SetScorePacket::remove(vec![ScoreInfo::for_removal(7, "points".into(), 3)]));
        let sent = session.take_sent::<SetScorePacket>();
        assert_eq!(sent.len(), 1, "{game_version}");
        assert_eq!((sent[0].infos[0].scoreboard_id, &sent[0].infos[0].objective_id[..]), (7, "points2"));
    }
}

#[tokio::test]
async fn an_immediate_packet_gets_a_batch_of_its_own() {
    let mut listener = listener_for_test().await;
    let (client, connection) = tokio::join!(Connection::connect_raknet(listener.address()), listener.accept());
    let client = client.unwrap();
    let connection = SessionConnection::new(GeyserSession::on_connection_for_test(connection.unwrap()).into());
    let time = bedrock_channel::<SetTimePacket>("test");
    let send = |time_of_day, flags: &[PacketFlag]| {
        let packet = SetTimePacket { time: time_of_day };
        connection.network().send_packet(&time, &packet, MessageDirection::Clientbound, flags).unwrap();
    };
    // Nothing is sent before the test waits, so these could all share one batch
    send(1, &[]);
    send(2, &[]);
    send(3, &[PacketFlag::Immediate]);
    send(4, &[]);
    let mut batches = Vec::new();
    while batches.iter().sum::<usize>() < 4 {
        batches.push(client.recv_raw().await.unwrap().len());
    }
    assert_eq!(batches, [2, 1, 1]);
}

#[tokio::test]
async fn packets_that_wait_for_the_game_pass_the_handlers() {
    let session = GeyserSession::shared_for_test().await;
    let sender = Arc::downgrade(&session);
    let handler = move |message: &mut geyserite_api::network::message::PacketMessage<SetTimePacket>| {
        // Doesn't have to wait for the queue
        if message.packet().time == 1 {
            sender.upgrade().unwrap().queue_post_start_game_packet(&SetTimePacket { time: 10 });
        }
        message.packet_mut().time += 1;
        Ok(HandlerState::Modified)
    };
    event(&session).define_packet(&bedrock_channel("test")).clientbound(handler).register().unwrap();
    session.queue_post_start_game_packet(&SetTimePacket { time: 1 });
    session.queue_post_start_game_packet(&SetTimePacket { time: 2 });
    assert!(session.sent_packets.lock().is_empty());
    session.send_post_start_game_packets();
    let times = |session: &GeyserSession| -> Vec<_> {
        session.take_sent::<SetTimePacket>().iter().map(|packet| packet.time).collect()
    };
    assert_eq!(times(&session), [2, 3, 11]);
    // Nothing has to wait anymore
    session.queue_post_start_game_packet(&SetTimePacket { time: 3 });
    assert_eq!(times(&session), [4]);
}

#[tokio::test]
async fn a_failing_handler_disconnects_the_client() {
    let session = GeyserSession::shared_for_test().await;
    let builder = event(&session).define_packet(&bedrock_channel::<SetTimePacket>("test"));
    builder.serverbound(|_| Err("no".into())).register().unwrap();
    assert_eq!(session.bedrock_packet_received(SetTimePacket::packet_id(), Bytes::from_static(&[2])), None);
    assert!(session.is_closed());
}

#[tokio::test]
async fn packets_in_place_of_the_other_side_wait_for_their_task() {
    let session = GeyserSession::shared_for_test().await;
    let connection = SessionConnection::new(session.clone());
    let time = bedrock_channel::<SetTimePacket>("test");
    connection.network().send_packet(&time, &SetTimePacket { time: 1 }, MessageDirection::Serverbound, &[]).unwrap();
    let packet = session.network().next_from_client().await;
    assert_eq!(packet, (SetTimePacket::packet_id(), Bytes::from_static(&[2])));

    let keep_alive = java_channel::<ClientboundKeepAlivePacket>("test");
    let packet = ClientboundKeepAlivePacket { id: 3 };
    connection.network().send_packet(&keep_alive, &packet, MessageDirection::Clientbound, &[]).unwrap();
    let (state, packet) = session.network().next_from_server().await;
    assert_eq!(state, geyserite_protocol_java::ProtocolState::Game);
    assert_eq!(packet.data, 3i64.to_be_bytes()[..]);
}
