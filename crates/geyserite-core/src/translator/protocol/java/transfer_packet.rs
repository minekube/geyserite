//! Java transfer packet translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaTransferPacketTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaTransferPacketTranslator.java
//!
//! This translator handles server transfers (1.20.5+).
//! When the Java server tells the client to transfer to another server,
//! we either initiate a Bedrock transfer or disconnect the client.

use geyserite_api::{EventBus, ServerTransferEvent};
use geyserite_protocol_java::packets::ClientboundTransferPacket;

use crate::geyser::Geyser;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translator for Java transfer packets
pub struct JavaTransferPacketTranslator;

impl PacketTranslator<ClientboundTransferPacket> for JavaTransferPacketTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundTransferPacket) {
        use bedrock_protocol_rs::packet::{DisconnectFailReason, DisconnectPacket, TransferPacket};

        tracing::info!(
            "Server transfer requested to {}:{}",
            packet.host,
            packet.port
        );

        // Fire ServerTransferEvent to allow extensions to modify the transfer destination
        // Extensions can set a Bedrock destination to redirect the player
        let mut event = ServerTransferEvent::new_simple(packet.host.clone(), packet.port);

        // Fire the event through the event bus
        if let Some(geyser) = Geyser::try_instance() {
            geyser.event_bus().fire(&mut event);
        }

        // Check if extensions set a Bedrock destination
        let bedrock_host = event.bedrock_host();
        let bedrock_port = event.bedrock_port();

        if let Some(host) = bedrock_host {
            if !host.is_empty() && bedrock_port > 0 {
                // Transfer to the extension-specified Bedrock server
                let transfer_packet = TransferPacket::new(host, bedrock_port as u16);
                session.send_packet(&transfer_packet);

                tracing::info!(
                    "Sent transfer packet to Bedrock client (via event): {}:{}",
                    host,
                    bedrock_port
                );
                return;
            }
        }

        // No extension set a Bedrock destination - disconnect the player
        // This matches Java Geyser's behavior: if bedrockHost/Port are not set,
        // the player is disconnected with a transfer message
        tracing::info!("No Bedrock transfer destination set by extensions, disconnecting player");

        let disconnect = DisconnectPacket {
            reason: DisconnectFailReason::Unknown,
            message_skipped: false,
            kick_message: "disconnect.transfer".to_string(),
            filtered_message: String::new(),
        };
        session.send_packet(&disconnect);
    }
}

impl JavaTransferPacketTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaTransferPacketTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundTransferPacket {
            host: "play.example.com".to_string(),
            port: 19132,
            properties: Vec::new(),
        };

        assert_eq!(packet.host, "play.example.com");
        assert_eq!(packet.port, 19132);
    }

    #[test]
    fn test_empty_host() {
        let packet = ClientboundTransferPacket {
            host: String::new(),
            port: 25565,
            properties: Vec::new(),
        };

        assert!(packet.host.is_empty());
    }

    #[test]
    fn test_port_conversion() {
        // Test that i32 port can be converted to u16 safely
        let packet = ClientboundTransferPacket {
            host: "test.com".to_string(),
            port: 19132,
            properties: Vec::new(),
        };
        let bedrock_port = packet.port as u16;
        assert_eq!(bedrock_port, 19132u16);
    }
}
