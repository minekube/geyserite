//! Java disconnect translator
//!
//! Ported from: org/geysermc/geyser/session/GeyserSession.java (disconnect handling)
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/GeyserSession.java
//!
//! Handles disconnect packets from the Java server by closing the session
//! and forwarding the disconnect reason to the Bedrock client.

use bedrock_protocol_rs::packet::{DisconnectPacket, DisconnectFailReason};

use geyserite_protocol_java::packets::clientbound::ClientboundDisconnectPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::translator::text::convert_message_lenient;

/// Translates Java disconnect packets
///
/// When the Java server disconnects us, we need to forward that
/// to the Bedrock client and close the session.
///
/// The disconnect reason comes as a JSON text component which must be
/// parsed and converted to Bedrock's legacy formatting codes.
pub struct JavaDisconnectTranslator;

impl PacketTranslator<ClientboundDisconnectPacket> for JavaDisconnectTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundDisconnectPacket) {
        // Parse JSON text component and convert to Bedrock format
        // The reason can be:
        // - Plain text string
        // - JSON object like {"text": "Reason"}
        // - JSON object like {"translate": "disconnect.kicked"}
        // - Complex nested components with colors and formatting
        let locale = session.locale();
        let reason = convert_message_lenient(&packet.reason, &locale);

        tracing::info!(
            "Received disconnect from Java server: {} (raw: {})",
            crate::privacy::runtime_detail(&reason),
            crate::privacy::runtime_detail(&packet.reason)
        );

        // Send disconnect packet to Bedrock client
        let disconnect_packet = DisconnectPacket {
            reason: DisconnectFailReason::Unknown,
            message_skipped: false,
            kick_message: reason.clone(),
            filtered_message: reason,
        };

        session.send_packet(&disconnect_packet);

        // Mark session as closed
        // Note: The actual close will be handled by the session manager
        // when it detects the session is marked as closed
    }
}
