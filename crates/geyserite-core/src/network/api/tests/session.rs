//! What extensions see and send in a session

use bedrock_protocol_rs::network::Connection;
use bedrock_protocol_rs::packet::{
    CameraInstructionPacket, DisconnectPacket, ScoreInfo, SetScorePacket, SetTimePacket, ToastRequestPacket,
    VersionedPacket,
};
use bytes::Bytes;
use geyserite_api::network::message::PacketMessage;
use geyserite_api::{CameraData, GeyserConnection, MessageDirection, PacketFlag, ProtocolState};
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::packets::clientbound::ClientboundKeepAlivePacket;
use geyserite_protocol_java::packets::serverbound::{
    ServerboundConfigurationAcknowledgedPacket, ServerboundCustomPayloadPacket, ServerboundFinishConfigurationPacket,
    ServerboundKeepAlivePacket,
};
use geyserite_protocol_java::{MinecraftPacket, MINECRAFT_CODEC};
use parking_lot::Mutex;
use tokio::io::AsyncReadExt;
use tokio::net::TcpListener;

use super::*;
use crate::network::api::{bedrock_channel, java_channel};
use crate::network::DownstreamSession;
use crate::session::lifecycle::SessionConnection;
use crate::session::listener_for_test;
use crate::translator::protocol::java::finish_configuration::{
    ClientboundFinishConfigurationPacket, JavaFinishConfigurationTranslator,
};
use crate::translator::protocol::java::start_configuration::{
    ClientboundStartConfigurationPacket, JavaStartConfigurationTranslator,
};
use crate::translator::PacketTranslator;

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
async fn a_server_can_not_fill_the_memory_before_the_game_starts() {
    let session = GeyserSession::shared_for_test().await;
    let packet = Bytes::from(vec![5; 1_000_000]);
    for _ in 0..4 {
        session.queue_post_start_game_bytes(packet.clone());
        assert!(!session.is_closed());
    }
    session.queue_post_start_game_bytes(packet.clone());
    assert!(session.is_closed());
    let [kick] = &session.take_sent::<DisconnectPacket>()[..] else { panic!("they don't know why") };
    assert_eq!(kick.kick_message, "The server sent too much before the game started.");
    // Nothing of it stays or comes back
    session.queue_post_start_game_bytes(packet);
    assert_eq!(session.upstream().write().next_post_start_game_packet(), None);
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
async fn handlers_can_ask_for_what_is_locked_while_a_packet_is_sent() {
    let session = GeyserSession::shared_for_test().await;
    session.start_event_loop();
    let (weak, seen) = (Arc::downgrade(&session), Arc::new(Mutex::new(Vec::new())));
    let handler = {
        let seen = seen.clone();
        move |_: &mut PacketMessage<CameraInstructionPacket>| {
            let session = weak.upgrade().unwrap();
            let fov = session.fov();
            // This is sent before the packet that is handled
            if fov == Some(50.0) {
                session.set_fov(Some(60.0))?;
            }
            seen.lock().push(fov);
            Ok(HandlerState::Unhandled)
        }
    };
    event(&session).define_packet(&bedrock_channel("test")).clientbound(handler).register().unwrap();

    // Once from a thread of an extension, and once from a task
    session.set_fov(Some(40.0)).unwrap();
    session.wait_for_event_loop().await;
    session.execute_in_event_loop(|session| {
        session.send_packet(&SetTimePacket { time: 1 });
        session.set_fov(Some(50.0)).unwrap();
        session.send_packet(&SetTimePacket { time: 2 });
        assert!(session.take_sent::<SetTimePacket>().is_empty(), "nothing is sent before the task ends");
    });
    session.wait_for_event_loop().await;
    assert_eq!(*seen.lock(), [40.0, 50.0, 60.0].map(Some));
    let sent = session.sent_packets.lock().iter().map(|packet| packet[0]).collect::<Vec<_>>();
    let (camera, time) = (CameraInstructionPacket::packet_id(), SetTimePacket::packet_id());
    // The id of the camera has two bytes
    let camera = camera as u8 | 0x80;
    assert_eq!(sent, [camera, time as u8, camera, camera, time as u8]);
}

/// These handlers run on the tasks of the connections, not in the event loop
#[tokio::test]
async fn handlers_of_received_packets_send_in_order() {
    let session = GeyserSession::shared_for_test().await;
    session.start_event_loop();
    let connection = SessionConnection::shared(session.clone());
    let send_two = move || {
        connection.send_toast("first", "");
        let time = bedrock_channel::<SetTimePacket>("test");
        connection.network().send_packet(&time, &SetTimePacket { time: 2 }, MessageDirection::Clientbound, &[])
    };
    let send_two_as_well = send_two.clone();
    let from_client = event(&session).define_packet(&bedrock_channel::<SetTimePacket>("test"));
    from_client.serverbound(move |_| Ok(send_two().map(|()| HandlerState::Unhandled)?)).register().unwrap();
    let from_server = event(&session).define_packet(&java_channel::<ClientboundKeepAlivePacket>("test"));
    from_server.clientbound(move |_| Ok(send_two_as_well().map(|()| HandlerState::Unhandled)?)).register().unwrap();

    let sent = || session.sent_packets.lock().drain(..).map(|packet| packet[..2].to_vec()).collect::<Vec<_>>();
    let toast = ToastRequestPacket::packet_id();
    let expected = [vec![toast as u8 | 0x80, (toast >> 7) as u8], vec![SetTimePacket::packet_id() as u8, 4]];

    let received = session.bedrock_packet_received(SetTimePacket::packet_id(), Bytes::from_static(&[2]));
    assert!(received.is_some());
    assert_eq!(sent(), expected);

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (downstream, _reader) = DownstreamSession::connect(listener.local_addr().unwrap(), None).await.unwrap();
    downstream.set_state_sync(geyserite_protocol_java::ProtocolState::Game);
    let packets = MINECRAFT_CODEC.get_registry(geyserite_protocol_java::ProtocolState::Game).unwrap();
    let id = packets.get_clientbound_id::<ClientboundKeepAlivePacket>().unwrap();
    let packet = RawPacket::new(id, Bytes::from_static(&[0; 8]));
    assert!(session.java_packet_received(&downstream, packet).is_some());
    assert_eq!(sent(), expected);
}

#[tokio::test]
async fn other_threads_leave_the_packets_of_a_task_alone() {
    let session = GeyserSession::shared_for_test().await;
    session.start_event_loop();
    let time = bedrock_channel::<SetTimePacket>("test");
    let sender = Arc::downgrade(&session);
    let handler = move |message: &mut PacketMessage<SetTimePacket>| {
        if message.packet().time == 100 {
            sender.upgrade().unwrap().send_packet(&SetTimePacket { time: 99 });
        }
        Ok(HandlerState::Unhandled)
    };
    event(&session).define_packet(&time).clientbound(handler).register().unwrap();

    let connection = SessionConnection::new(session.clone());
    session.execute_in_event_loop(move |session| {
        session.send_packet(&SetTimePacket { time: 1 });
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let packet = SetTimePacket { time: 100 };
                connection.network().send_packet(&time, &packet, MessageDirection::Clientbound, &[]).unwrap();
            });
        });
        session.send_packet(&SetTimePacket { time: 2 });
    });
    session.wait_for_event_loop().await;
    let times: Vec<_> = session.take_sent::<SetTimePacket>().iter().map(|packet| packet.time).collect();
    assert_eq!(times, [99, 100, 1, 2]);
}

/// After this answer the server reads every packet as one of the game
#[tokio::test]
async fn packets_of_the_configuration_leave_before_it_ends() {
    let session = GeyserSession::shared_for_test().await;
    session.start_event_loop();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (downstream, _reader) = DownstreamSession::connect(listener.local_addr().unwrap(), None).await.unwrap();
    downstream.set_state_sync(geyserite_protocol_java::ProtocolState::Configuration);
    session.set_downstream(downstream);
    let counter = Counter::default();
    let handler = counter.handler::<PacketMessage<ServerboundKeepAlivePacket>>(HandlerState::Unhandled);
    event(&session).define_packet(&java_channel("test")).serverbound(handler).register().unwrap();

    session.execute_in_event_loop(|session| {
        session.send_java_packet(&ServerboundKeepAlivePacket::new(7));
        JavaFinishConfigurationTranslator.translate(session, ClientboundFinishConfigurationPacket);
    });
    session.wait_for_event_loop().await;
    let (mut server, _) = listener.accept().await.unwrap();
    let mut sent = [0; 12];
    server.read_exact(&mut sent).await.unwrap();
    // The length and the id of each
    assert_eq!(sent, [9, 4, 0, 0, 0, 0, 0, 0, 0, 7, 1, 3]);
}

/// An extension handles the answers and sends packets from a thread of its own, while the state changes
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_packet_has_an_id_of_another_state() {
    use geyserite_protocol_java::ProtocolState::{Configuration, Game};

    const SENT_EACH_TIME: i64 = 30;
    let session = GeyserSession::shared_for_test().await;
    session.start_event_loop();
    let (downstream, _reader, mut take) = DownstreamSession::with_queue().await;
    session.set_downstream(downstream.clone());
    let keep_alive = java_channel::<ServerboundKeepAlivePacket>("test");
    let handler = |_: &mut PacketMessage<ServerboundKeepAlivePacket>| Ok(HandlerState::Unhandled);
    event(&session).define_packet(&keep_alive).serverbound(handler).register().unwrap();
    let answers = java_channel::<ServerboundConfigurationAcknowledgedPacket>("test");
    event(&session).define_packet(&answers).serverbound(|_| Ok(HandlerState::Handled)).register().unwrap();

    let id = |state| MINECRAFT_CODEC.get_registry(state).unwrap().get_serverbound_id::<ServerboundKeepAlivePacket>();
    for round in 0..200 {
        let (before, after) = if round % 2 == 0 { (Configuration, Game) } else { (Game, Configuration) };
        let last = match before {
            Game => ServerboundConfigurationAcknowledgedPacket::PACKET_ID,
            _ => ServerboundFinishConfigurationPacket::PACKET_ID,
        };
        downstream.set_state_sync(before);
        let sending = std::thread::spawn({
            let (session, keep_alive) = (session.clone(), keep_alive.clone());
            move || {
                let connection = SessionConnection::new(session.clone());
                for number in 0..SENT_EACH_TIME {
                    session.send_java_packet(&ServerboundKeepAlivePacket::new(number));
                    // Doesn't wait for the others
                    let packet = ServerboundKeepAlivePacket::new(-1);
                    connection.network().send_packet(&keep_alive, &packet, MessageDirection::Serverbound, &[]).unwrap();
                }
            }
        });
        session.execute_in_event_loop(move |session| match before {
            Game => JavaStartConfigurationTranslator.translate(session, ClientboundStartConfigurationPacket),
            _ => JavaFinishConfigurationTranslator.translate(session, ClientboundFinishConfigurationPacket),
        });
        tokio::task::block_in_place(|| sending.join().unwrap());
        session.wait_for_event_loop().await;

        let sent = take();
        let end = sent.iter().position(|packet| packet.id == last).expect("the answer is sent");
        assert!(sent[..end].iter().all(|packet| Some(packet.id) == id(before)), "round {round}");
        assert!(sent[end + 1..].iter().all(|packet| Some(packet.id) == id(after)), "round {round}");
        // What we send ourselves is never lost
        let numbers = sent.iter().filter(|packet| packet.id != last);
        let numbers = numbers.map(|packet| i64::from_be_bytes(packet.data[..].try_into().unwrap()));
        assert!(numbers.filter(|number| *number >= 0).eq(0..SENT_EACH_TIME), "round {round}");
    }
}

#[tokio::test]
async fn the_last_packets_pass_the_handlers_before_the_connection_ends() {
    let session = GeyserSession::shared_for_test().await;
    session.start_event_loop();
    let counter = Counter::default();
    let handler = counter.handler::<PacketMessage<DisconnectPacket>>(HandlerState::Unhandled);
    event(&session).define_packet(&bedrock_channel("test")).clientbound(handler).register().unwrap();
    session.execute_in_event_loop(|session| {
        session.send_packet(&SetTimePacket { time: 1 });
        session.disconnect("Bye");
    });
    session.wait_for_event_loop().await;
    assert_eq!(counter.count(), 1);
    let sent = session.sent_packets.lock().iter().map(|packet| u32::from(packet[0])).collect::<Vec<_>>();
    assert_eq!(sent, [SetTimePacket::packet_id(), DisconnectPacket::packet_id()]);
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
