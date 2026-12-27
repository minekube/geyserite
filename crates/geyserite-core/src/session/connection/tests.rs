//! What extensions can do with a player, as the client and the server see it

use bedrock_protocol_rs::network::Connection;
use bedrock_protocol_rs::packet::{
    DisconnectPacket, ModalFormRequestPacket, ModalFormResponsePacket, PlayerListAction, PlayerListPacket,
    TransferPacket, VersionedPacket,
};
use geyserite_api::network::message::{ByteBufMessageBuffer, HandlerState, Message};
use geyserite_api::{
    api, BoxError, DefineNetworkChannelsState, GeyserApi, MessageDirection, NetworkChannel, PlatformType,
};
use geyserite_protocol_java::data::EntityType;
use geyserite_protocol_java::packets::serverbound::ServerboundPlayerActionPacket;
use parking_lot::Mutex;

use super::*;
use crate::auth::{AuthChainData, AuthPayloadKind, ClientData, IdentityData};
use crate::entity::PlayerEntity;
use crate::geyser::Geyser;
use crate::network::api::{bedrock_channel, define_event};
use crate::session::listener_for_test;
use crate::translator::protocol::bedrock::player_auth_input::tests::spawn;

async fn connected() -> (Arc<GeyserSession>, Arc<dyn GeyserConnection>) {
    let session = GeyserSession::shared_for_test().await;
    (session.clone(), SessionConnection::shared(session))
}

#[tokio::test]
async fn a_connection_tells_who_plays() {
    let (session, connection) = connected().await;
    assert_eq!((connection.version(), connection.platform()), ("unknown".to_owned(), BedrockPlatform::Unknown));
    assert_eq!((connection.join_address(), connection.join_port()), (None, None));

    session.set_auth_chain_data(AuthChainData {
        payload_kind: AuthPayloadKind::Token,
        identity: IdentityData {
            display_name: "Bedrock Alex".to_owned(),
            play_fab_id: Some("ABC".to_owned()),
            ..Default::default()
        },
        xbox_authed: true,
        chain: Vec::new(),
        token: None,
        client_data_jwt: String::new(),
    });
    session.set_client_data(ClientData {
        device_os: DeviceOS::NintendoSwitch,
        game_version: "26.71".to_owned(),
        language_code: "de_DE".to_owned(),
        ui_profile: UIProfile::Pocket,
        current_input_mode: crate::auth::InputMode::Touch,
        server_address: "http://play.example.com:19133:19133".to_owned(),
        ..Default::default()
    });
    assert_eq!((connection.name(), connection.java_username()), ("Bedrock Alex".to_owned(), None));
    assert!(connection.uuid().is_nil());
    session.set_username("Bedrock_Alex".to_owned());
    session.player_entity().base().set_uuid(Uuid::from_u128(5));
    assert_eq!(connection.player_uuid(), Some(Uuid::from_u128(5)));
    assert_eq!((connection.name(), connection.bedrock_username()), ("Bedrock_Alex".into(), "Bedrock Alex".into()));
    assert_eq!(connection.play_fab_id(), "ABC");
    assert_eq!((connection.version().as_str(), connection.language_code().as_str()), ("26.71", "de_DE"));
    assert_eq!((connection.platform(), connection.ui_profile()), (BedrockPlatform::Nx, UiProfile::Pocket));
    assert_eq!(connection.platform().to_string(), "Switch");
    assert_eq!(connection.input_mode(), InputMode::Touch);
    assert_eq!((connection.join_address().as_deref(), connection.join_port()), (Some("play.example.com"), Some(19133)));
    assert!(!connection.is_console() && connection.is_connected());
}

#[tokio::test]
async fn the_answer_of_a_form_comes_with_the_connection() {
    let (session, connection) = connected().await;
    let got = Arc::new(Mutex::new(None));
    let form = Form::simple("Shop").button("Buy").button("Sell").on_button({
        let got = got.clone();
        move |connection, button| *got.lock() = Some((connection.uuid(), button))
    });
    session.set_upstream_initialized(true);
    assert!(!connection.has_form_open());
    connection.send_form(form);
    assert!(connection.has_form_open());
    let request = session.wait_for_sent::<ModalFormRequestPacket>().await;
    assert!(request.form_data.contains("Shop"), "{}", request.form_data);

    let response =
        ModalFormResponsePacket { form_id: request.form_id, form_data: Some("1".to_owned()), ..Default::default() };
    session.form_cache().handle_response(&session, &response);
    assert_eq!(*got.lock(), Some((connection.uuid(), Some(1))));
    assert!(!connection.has_form_open());

    connection.send_form(Form::simple("Again").button("Ok"));
    connection.close_form();
    assert!(!connection.has_form_open());
}

#[tokio::test]
async fn toasts_and_transfers_reach_the_client() {
    let (session, connection) = connected().await;
    connection.send_toast("Hello", "You have mail");
    let toast = session.take_sent::<ToastRequestPacket>().pop().unwrap();
    assert_eq!((toast.title.as_str(), toast.content.as_str()), ("Hello", "You have mail"));

    assert!(connection.transfer(" ", 19132).is_err());
    assert!(session.take_sent::<TransferPacket>().is_empty());
    connection.transfer("play.example.com", 19133).unwrap();
    let transfer = session.take_sent::<TransferPacket>().pop().unwrap();
    assert_eq!((transfer.address.as_str(), transfer.port), ("play.example.com", 19133));

    connection.request_offhand_swap();
    let sent = std::mem::take(&mut *session.sent_java_packets.lock());
    assert!(sent.iter().any(|(id, _)| *id == ServerboundPlayerActionPacket::PACKET_ID), "{sent:?}");
}

#[tokio::test(start_paused = true)]
async fn a_skin_is_shown_for_everybody_the_player_knows() {
    let (session, connection) = connected().await;
    let own = Uuid::from_u128(1);
    session.player_entity().base().set_uuid(own);
    let mannequin = spawn(&session, 9, EntityType::Mannequin, (0.0, 64.0, 0.0));
    spawn(&session, 10, EntityType::Cow, (0.0, 64.0, 0.0));
    let listed = PlayerEntity::new(70, Uuid::from_u128(70), Some("Alex".to_owned()), None);
    session.entity_cache().read().add_player_entity(Arc::new(listed));

    let skin = |image: Vec<u8>| geyserite_api::SkinData {
        skin: geyserite_api::Skin::from_data("https://example.com/skin.png".to_owned(), image),
        cape: geyserite_api::Cape::from_data(String::new(), String::new(), Vec::new()),
        geometry: geyserite_api::SkinGeometry::wide().clone(),
    };
    let error = connection.send_skin(own, &skin(vec![0; 5])).unwrap_err();
    assert!(error.contains("5 bytes"), "{error}");

    let image = vec![200; 64 * 64 * 4];
    for uuid in [own, mannequin.uuid(), Uuid::from_u128(70)] {
        session.take_sent::<PlayerListPacket>();
        connection.send_skin(uuid, &skin(image.clone())).unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        let sent = session.take_sent::<PlayerListPacket>();
        let entries = sent.iter().find_map(|packet| match &packet.action {
            PlayerListAction::Add(entries) => Some(entries),
            PlayerListAction::Remove(_) => None,
        });
        let entry = &entries.expect("the skin was sent")[0];
        assert_eq!(entry.skin.skin_id, "https://example.com/skin.png");
        assert_eq!((entry.skin.skin_width, entry.skin.skin_data == image), (64, true));
    }
    session.take_sent::<PlayerListPacket>();
    for uuid in [Uuid::from_u128(10), Uuid::from_u128(99)] {
        connection.send_skin(uuid, &skin(image.clone())).unwrap();
    }
    tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    assert!(session.take_sent::<PlayerListPacket>().is_empty(), "cows and strangers have no skin");
}

#[tokio::test]
async fn extensions_find_players_through_the_api() {
    let geyser = Geyser::init(Default::default(), None);
    let (session, _) = connected().await;
    let uuid = Uuid::from_u128(0xa91);
    session.set_uuid(uuid);
    session.player_entity().base().set_uuid(uuid);
    session.set_xuid("api-test".to_owned());
    let api: &dyn GeyserApi = api().expect("Geyser is loaded");
    assert!(!api.is_bedrock_player(uuid));
    assert!(!api.send_form(uuid, Form::simple("a")));
    assert_eq!(api.transfer(uuid, "play.example.com", 1), Ok(false));

    geyser.session_manager().add_session(uuid, session.clone());
    assert!(api.is_bedrock_player(uuid));
    assert_eq!(api.connection_by_uuid(uuid).unwrap().uuid(), uuid);
    assert_eq!(api.connection_by_xuid("api-test").unwrap().uuid(), uuid);
    assert!(api.online_connections().iter().any(|connection| connection.uuid() == uuid));
    assert!(api.online_connections_count() >= 1);
    assert!(api.send_form(uuid, Form::simple("a")));
    assert!(session.has_form_open());
    assert_eq!(api.transfer(uuid, "play.example.com", 1), Ok(true));
    assert_eq!(session.take_sent::<TransferPacket>().len(), 1);
    geyser.session_manager().remove_session(&session);

    assert_eq!(api.platform_type(), PlatformType::Standalone);
    assert_eq!(api.bedrock_listener().port, geyser.config().bedrock.port);
    assert_eq!(api.default_remote_server().address, geyser.config().remote.address);
    assert_eq!(api.pack_directory(), api.config_directory().join("packs"));
    let versions = api.supported_bedrock_versions();
    let newest = versions.last().unwrap();
    assert_eq!((newest.protocol_version, newest.version_string.as_str()), (2259, "26.71"));
    assert_eq!(versions[0].version_string, "26.40");
    assert!(api.console_command_source().is_console());
    assert_eq!(api.username_prefix(), None);
}

/// Extensions often keep the connection in their handlers, and then nobody frees the session
#[tokio::test]
async fn handlers_with_the_connection_do_not_keep_a_player_who_left() {
    let (session, connection) = connected().await;
    session.start_event_loop();
    session.chunk_cache().write().add_empty_chunk(0, 0);
    session.java_registry_cache().set_for_test(&[("minecraft:trim_material", &[("minecraft:redstone", None)])]);
    session.component_cache().write().resolve_components(&session.java_registries());
    let has_components = || session.component_cache().read().get_resolved_components("minecraft:redstone").is_some();
    assert!(has_components());
    let forms = |title: &str| {
        let connection = connection.clone();
        Form::simple(title).on_button(move |_, _| connection.close_form())
    };
    let handle_packets = || {
        let connection = connection.clone();
        let channel = bedrock_channel::<TransferPacket>("test");
        let handler = define_event(&session, DefineNetworkChannelsState::LoggedIn).define_packet(&channel);
        handler.clientbound(move |_| {
            Ok(if connection.is_connected() { HandlerState::Unhandled } else { HandlerState::Handled })
        })
    };
    let ping = |session: &Arc<GeyserSession>| {
        let captured = session.clone();
        session.send_network_latency_stack_packet(5, true, move |_| drop(captured));
    };
    handle_packets().register().unwrap();
    let channel = NetworkChannel::of::<SentMessage>("test", "message").unwrap();
    // Its event has the session as well
    let builder = define_event(&session, DefineNetworkChannelsState::LoggedIn).define(&channel, |_| Ok(SentMessage));
    builder.clientbound(|_| Ok(HandlerState::Unhandled)).register().unwrap();
    connection.send_form(forms("before"));
    ping(&session);
    // Waits already when the player leaves
    session.execute_in_event_loop(|session| assert_eq!(session.chunk_cache().read().len(), 1));

    connection.disconnect("bye");
    session.wait_for_event_loop().await;
    assert!(session.chunk_cache().read().is_empty() && !session.network().has_packet_handlers());
    assert!(!has_components(), "they keep the registries of the server");
    assert!(!connection.has_form_open() && connection.network().registered_channels().is_empty());

    // Extensions don't notice right away that the player is gone
    handle_packets().register().unwrap();
    connection.send_form(forms("after"));
    ping(&session);
    assert!(!connection.has_form_open() && connection.network().registered_channels().is_empty());
    assert!(!connection.is_connected());
    connection.send_toast("Hello", "You have mail");
    let message = SentMessage;
    connection.network().send(&channel, &message, MessageDirection::Serverbound, &[]).expect("nobody hears it");
    connection.disconnect("bye again");

    let session = Arc::downgrade(&{ session });
    drop(connection);
    for _ in 0..100 {
        if session.strong_count() == 0 {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("{} still have the session", session.strong_count());
}

#[tokio::test]
async fn a_failure_while_a_player_leaves_does_not_keep_them() {
    let (session, _) = connected().await;
    let uuid = Uuid::from_u128(0x4833);
    session.player_entity().base().set_uuid(uuid);
    session.set_uuid(uuid);
    let players = Geyser::instance().session_manager();
    players.add_session(uuid, session.clone());
    session.panics_at_the_end.store(true, std::sync::atomic::Ordering::Release);

    let leaving = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| session.disconnect("bye")));
    assert!(leaving.is_err());
    assert!(players.get_session(&uuid).is_none());
    assert!(session.is_closed() && session.upstream().read().is_closed());
    // The connection ends as well, which has nothing left to do
    session.disconnect("bye");
}

struct SentMessage;

impl Message for SentMessage {
    fn encode(&self, _: &mut ByteBufMessageBuffer) -> Result<(), BoxError> {
        Ok(())
    }
}

/// With handlers a packet waits for them, and the connection is closed right after it
#[tokio::test]
async fn a_player_hears_why_they_have_to_leave_with_handlers_too() {
    for in_event_loop in [false, true] {
        let mut listener = listener_for_test().await;
        let (client, connection) = tokio::join!(Connection::connect_raknet(listener.address()), listener.accept());
        let client = client.unwrap();
        let session = GeyserSession::shared_for_test_on(connection.unwrap());
        session.start_event_loop();
        let channel = bedrock_channel::<TransferPacket>("test");
        let event = define_event(&session, DefineNetworkChannelsState::LoggedIn);
        event.define_packet(&channel).clientbound(|_| Ok(HandlerState::Unhandled)).register().unwrap();

        if in_event_loop {
            session.execute_in_event_loop(|session| session.disconnect("You were kicked"));
        } else {
            session.disconnect("You were kicked");
        }
        let kicked = async {
            loop {
                for (id, mut data) in client.recv().await.expect("the client hears it before the end") {
                    if id == DisconnectPacket::packet_id() {
                        return DisconnectPacket::deserialize(&mut data, session.protocol_version())
                            .unwrap()
                            .kick_message;
                    }
                }
            }
        };
        let kicked = tokio::time::timeout(std::time::Duration::from_secs(5), kicked).await;
        assert_eq!(kicked.expect("it is sent at once"), "You were kicked");
    }
}
