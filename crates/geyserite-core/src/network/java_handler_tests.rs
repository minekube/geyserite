//! What happens with the packets of a Java server that need no other session state

use std::sync::Arc;

use bytes::BytesMut;
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::packets::clientbound::*;
use geyserite_protocol_java::packets::serverbound::ServerboundCookieResponsePacket;
use geyserite_protocol_java::registry::MinecraftPacket;
use geyserite_protocol_java::state::ProtocolState;
use geyserite_protocol_java::MINECRAFT_CODEC;

use super::java_handler::JavaPacketHandler;
use crate::session::GeyserSession;

/// Receives a packet in the game state
fn receive<P: MinecraftPacket + 'static>(session: &Arc<GeyserSession>, packet: P) {
    let registry = MINECRAFT_CODEC.get_registry(ProtocolState::Game).unwrap();
    let id = registry.get_clientbound_id::<P>().expect("the packet is in the game state");
    let mut data = BytesMut::new();
    packet.serialize(&mut data);
    JavaPacketHandler::new(session.clone()).handle_packet(&RawPacket::new(id, data.freeze()));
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

    // It is the same name without the namespace
    receive(&session, ClientboundStoreCookiePacket { key: "lobby".into(), value: vec![4] });
    receive(&session, ClientboundCookieRequestPacket { key: "minecraft:lobby".into() });
    assert_eq!(cookie_responses(&session), [("minecraft:lobby".into(), Some(vec![4]))]);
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
