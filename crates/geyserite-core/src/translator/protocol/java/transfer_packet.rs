//! Java transfer packet translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaTransferPacketTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaTransferPacketTranslator.java

use geyserite_api::{EventBus, ServerTransferEvent};
use geyserite_protocol_java::packets::ClientboundTransferPacket;
use serde_json::json;

use crate::geyser::Geyser;
use crate::session::lifecycle::SessionConnection;
use crate::session::GeyserSession;
use crate::telemetry::EndReason;
use crate::translator::PacketTranslator;

/// Sends the player to the Bedrock address an extension knows for the Java server
pub struct JavaTransferPacketTranslator;

impl PacketTranslator<ClientboundTransferPacket> for JavaTransferPacketTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundTransferPacket) {
        if let (Some(geyser), Some(connection)) = (Geyser::try_instance(), session.get_arc()) {
            let connection = Box::new(SessionConnection::new(connection));
            let mut event = ServerTransferEvent::new(connection, packet.host, packet.port, session.cookies());
            geyser.event_bus().fire(&mut event);

            let host = event.bedrock_host().filter(|host| !host.trim().is_empty());
            if let (Some(host), Ok(port)) = (host, u16::try_from(event.bedrock_port())) {
                session.transfer(host, port);
                return;
            }
        }
        // The server doesn't want them anymore, and they can't go where it sends them
        session.telemetry().ends_because(EndReason::KickedByServer);
        session.disconnect_with(&json!({ "translate": "disconnect.transfer" }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn without_a_known_bedrock_address_the_player_has_to_leave() {
        let session = GeyserSession::for_test().await;
        let packet = ClientboundTransferPacket { host: "play.example.com".into(), port: 25565, properties: Vec::new() };
        JavaTransferPacketTranslator.translate(&session, packet);
        assert!(session.is_closed());
    }
}
