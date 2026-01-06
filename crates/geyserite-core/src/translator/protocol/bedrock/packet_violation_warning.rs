//! Bedrock packet violation warning translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockPacketViolationWarningTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockPacketViolationWarningTranslator.java
//!
//! Handles packet violation warnings sent by the Bedrock client.
//! These indicate protocol issues that developers need to know about.

use bedrockrs_proto::v786::packets::PacketViolationWarningPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Bedrock packet violation warnings
///
/// These warnings indicate issues with packets we sent to the client
/// and are useful for debugging protocol issues.
pub struct BedrockPacketViolationWarningTranslator;

impl PacketTranslator<PacketViolationWarningPacket> for BedrockPacketViolationWarningTranslator {
    fn translate(&self, session: &GeyserSession, packet: PacketViolationWarningPacket) {
        // Not translated since this is something that the developers need to know
        tracing::error!(
            "Packet violation warning from client ({}): type={:?}, severity={:?}, packet_id={:?}, context={}",
            session.username(),
            packet.violation_type,
            packet.violation_severity,
            packet.violating_packet_id,
            packet.violation_context
        );
    }
}
