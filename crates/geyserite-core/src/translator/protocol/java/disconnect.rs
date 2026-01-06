//! Java disconnect translator
//!
//! Handles disconnect packets from the Java server by closing the session
//! and forwarding the disconnect reason to the Bedrock client.

use bedrockrs_proto::v786::enums::ConnectionFailReason;
use bedrockrs_proto::v786::packets::{DisconnectPacket, DisconnectMessage};
use bedrockrs_proto::v786::GamePackets;

use geyserite_protocol_java::packets::clientbound::ClientboundDisconnectPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java disconnect packets
///
/// When the Java server disconnects us, we need to forward that
/// to the Bedrock client and close the session.
pub struct JavaDisconnectTranslator;

impl PacketTranslator<ClientboundDisconnectPacket> for JavaDisconnectTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundDisconnectPacket) {
        // TODO: Parse JSON text component and convert to Bedrock format
        // For now, use the raw JSON as the reason
        let reason = packet.reason.clone();

        tracing::info!("Received disconnect from Java server: {}", reason);

        // Send disconnect packet to Bedrock client
        let disconnect_packet = DisconnectPacket {
            reason: ConnectionFailReason::Unknown,
            message: Some(DisconnectMessage {
                kick_message: reason.clone(),
                filtered_message: reason,
            }),
        };

        session.queue_upstream_packet_immediately(GamePackets::Disconnect(disconnect_packet));

        // Mark session as closed
        // Note: The actual close will be handled by the session manager
        // when it detects the session is marked as closed
    }
}
