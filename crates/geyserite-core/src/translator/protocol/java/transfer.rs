//! Java transfer packet translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaTransferPacketTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaTransferPacketTranslator.java
//!
//! This translator handles server transfers (1.20.5+).
//! When the Java server tells the client to transfer to another server,
//! we either initiate a Bedrock transfer or disconnect the client.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Java transfer packet
///
/// Sent when the server wants to transfer the player to another server.
/// Added in Java 1.20.5 (protocol 766).
#[derive(Debug, Clone)]
pub struct ClientboundTransferPacket {
    /// Target server host
    pub host: String,
    /// Target server port
    pub port: u16,
}

/// Translator for Java transfer packets
pub struct JavaTransferTranslator;

impl PacketTranslator<ClientboundTransferPacket> for JavaTransferTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundTransferPacket) {
        use bedrockrs_proto::v786::packets::TransferPlayerPacket;
        use bedrockrs_proto::v786::GamePackets;

        tracing::info!(
            "Server transfer requested to {}:{}",
            packet.host,
            packet.port
        );

        // TODO: Fire ServerTransferEvent and allow plugins to modify the destination
        // For now, we'll send the transfer packet directly to the Bedrock client

        // Check if we have a valid destination
        if packet.host.is_empty() {
            // Disconnect if no valid destination
            tracing::warn!("Transfer requested but host is empty, disconnecting");

            // Send disconnect packet to Bedrock client
            use bedrockrs_proto::v786::packets::{DisconnectPacket, DisconnectMessage};
            use bedrockrs_proto::v786::enums::ConnectionFailReason;

            let disconnect = DisconnectPacket {
                reason: ConnectionFailReason::Unknown,
                message: Some(DisconnectMessage {
                    kick_message: "disconnect.transfer".to_string(),
                    filtered_message: String::new(),
                }),
            };
            session.send_upstream_packet(GamePackets::Disconnect(disconnect));
            return;
        }

        // Send transfer packet to Bedrock client
        let transfer_packet = TransferPlayerPacket {
            server_address: packet.host.clone(),
            server_port: packet.port,
            reload_world: false,
        };

        session.queue_upstream_packet(GamePackets::TransferPlayer(transfer_packet));

        tracing::info!(
            "Sent transfer packet to Bedrock client: {}:{}",
            packet.host,
            packet.port
        );
    }
}

impl JavaTransferTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaTransferTranslator {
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
        };

        assert_eq!(packet.host, "play.example.com");
        assert_eq!(packet.port, 19132);
    }

    #[test]
    fn test_empty_host() {
        let packet = ClientboundTransferPacket {
            host: String::new(),
            port: 25565,
        };

        assert!(packet.host.is_empty());
    }
}
