//! What happens with the packets of a Java server that need no other session state

use std::sync::Arc;

use bytes::BytesMut;
use geyserite_protocol_java::data::{write_nbt, DataComponentType, NbtComponentSerializer};
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::packets::clientbound::*;
use geyserite_protocol_java::packets::serverbound::ServerboundCookieResponsePacket;
use geyserite_protocol_java::registry::MinecraftPacket;
use geyserite_protocol_java::state::ProtocolState;
use geyserite_protocol_java::MINECRAFT_CODEC;
use serde_json::json;

use super::java_handler::JavaPacketHandler;
use crate::session::GeyserSession;

/// Receives a packet in the game state
fn receive<P: MinecraftPacket + 'static>(session: &Arc<GeyserSession>, packet: P) {
    let registry = MINECRAFT_CODEC.get_registry(ProtocolState::Game).unwrap();
    let id = registry.get_clientbound_id::<P>().expect("the packet is in the game state");
    let mut data = BytesMut::new();
    packet.serialize(&mut data);
    JavaPacketHandler::new(session.clone()).handle_packet(RawPacket::new(id, data.freeze()));
}

fn cookie_responses(session: &GeyserSession) -> Vec<(String, Option<Vec<u8>>)> {
    std::mem::take(&mut *session.sent_java_packets.lock())
        .into_iter()
        .filter(|(id, _)| *id == ServerboundCookieResponsePacket::PACKET_ID)
        .map(|(_, mut data)| ServerboundCookieResponsePacket::deserialize(&mut data).unwrap())
        .map(|packet| (packet.key, packet.payload))
        .collect()
}

#[tokio::test]
async fn a_server_gets_back_the_cookie_it_stored() {
    let session = Arc::new(GeyserSession::for_test().await);
    let key = "server:lobby".to_string();

    receive(&session, ClientboundCookieRequestPacket { key: key.clone() });
    assert_eq!(cookie_responses(&session), [(key.clone(), None)]);

    receive(&session, ClientboundStoreCookiePacket { key: key.clone(), value: vec![1, 2, 3] });
    receive(&session, ClientboundCookieRequestPacket { key: key.clone() });
    assert_eq!(cookie_responses(&session), [(key, Some(vec![1, 2, 3]))]);
}

#[tokio::test]
async fn a_cookie_without_a_namespace_is_one_of_minecraft() {
    let session = Arc::new(GeyserSession::for_test().await);
    let full = "minecraft:lobby".to_string();

    receive(&session, ClientboundStoreCookiePacket { key: "lobby".to_string(), value: vec![1] });
    for key in ["minecraft:lobby", "lobby", ":lobby"] {
        receive(&session, ClientboundCookieRequestPacket { key: key.to_string() });
        assert_eq!(cookie_responses(&session), [(full.clone(), Some(vec![1]))]);
    }
    assert!(session.cookies().contains_key(&full));
}

#[tokio::test]
async fn a_cookie_whose_key_is_not_valid_is_left_out() {
    let session = Arc::new(GeyserSession::for_test().await);
    let key = "The Lobby".to_string();

    receive(&session, ClientboundStoreCookiePacket { key: key.clone(), value: vec![1] });
    receive(&session, ClientboundCookieRequestPacket { key });
    assert!(session.cookies().is_empty());
    assert!(cookie_responses(&session).is_empty());
    assert!(!session.is_closed());
}

#[tokio::test]
async fn a_server_can_change_its_links_in_the_game() {
    let session = Arc::new(GeyserSession::for_test().await);
    let link = ServerLinkEntry { link_type: ServerLinkType::BuiltIn(6), url: "https://example.com".to_string() };

    receive(&session, ClientboundServerLinksPacket { links: vec![link] });

    let links = session.server_links();
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].url, "https://example.com");
}

/// In Java the constructors of adventure refuse them while the packet is decoded (`PacketCodec.decode`), and
/// `GeyserSessionAdapter.packetError` only logs that. So nobody sees the packet, and the player stays.
#[tokio::test]
async fn a_packet_with_an_impossible_text_is_left_out() {
    let session = GeyserSession::shared_for_test().await;
    session.set_logged_in(true);
    session.connect();
    session.set_spawned(true);
    session.set_sent_spawn_packet(true);
    let slot = |text: &serde_json::Value| {
        let mut data = BytesMut::from(&[0, 1, 0, 36, 1, 1, 1, 0, DataComponentType::CustomName as u8][..]);
        write_nbt(&mut data, &NbtComponentSerializer::json_component_to_tag(&text.to_string()));
        let registry = MINECRAFT_CODEC.get_registry(ProtocolState::Game).unwrap();
        let id = registry.get_clientbound_id::<ClientboundContainerSetSlotPacket>().unwrap();
        JavaPacketHandler::new(session.clone()).handle_packet(RawPacket::new(id, data.freeze()));
        session.player_inventory().read().get_item(36).custom_name()
    };
    // Whether the client gets something
    let chat = |text: &serde_json::Value| {
        session.sent_packets.lock().clear();
        receive(&session, ClientboundSystemChatPacket { content: text.to_string(), overlay: false });
        !session.sent_packets.lock().is_empty()
    };
    let click = |action: &str, field: &str, value: serde_json::Value| json!({"text": "a", "click_event": {"action": action, field: value}});

    let cases = [
        (
            json!({"nbt": "a", "storage": "a:b", "interpret": true}),
            json!({"nbt": "a", "storage": "a:b", "interpret": true, "plain": true}),
        ),
        (click("open_url", "url", json!("https://a.b/c")), click("open_url", "url", json!("https://a.b/c d"))),
        (click("change_page", "page", json!(1)), click("change_page", "page", json!(0))),
        (json!({"player": {"name": "Notch"}}), json!({"player": {"name": "Not a name"}})),
    ];
    for (possible, impossible) in cases {
        assert!(chat(&possible), "{possible}");
        assert!(!chat(&impossible), "{impossible}");
        let name = slot(&possible);
        assert!(name.is_some(), "{possible}");
        // The item from before is still there
        assert_eq!(slot(&impossible), name, "{impossible}");
        assert_ne!(slot(&json!("another")), name);
        assert!(!session.is_closed());
    }
}
