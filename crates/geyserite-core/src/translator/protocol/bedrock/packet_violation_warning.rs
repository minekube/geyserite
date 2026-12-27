//! Bedrock packet violation warning translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockPacketViolationWarningTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockPacketViolationWarningTranslator.java
//!
//! Handles packet violation warnings sent by the Bedrock client.
//! These indicate protocol issues that developers need to know about.

use bedrock_protocol_rs::packet::PacketViolationWarningPacket;

use crate::session::GeyserSession;
use crate::telemetry::EndReason;
use crate::translator::PacketTranslator;
use crate::GeyserImpl;

/// Translates Bedrock packet violation warnings
///
/// These warnings indicate issues with packets we sent to the client
/// and are useful for debugging protocol issues. In debug mode the
/// warning is logged with the first KiB of the context of the client. Otherwise
/// only a sanitized, truncated summary is logged and the client is
/// disconnected, matching Geyser@864c62cdd.
pub struct BedrockPacketViolationWarningTranslator;

impl PacketTranslator<PacketViolationWarningPacket> for BedrockPacketViolationWarningTranslator {
    fn translate(&self, session: &GeyserSession, packet: PacketViolationWarningPacket) {
        // Not translated since this is something that the developers need to know
        let logger = GeyserImpl::instance().logger();
        if logger.is_debug() {
            logger.error(&format!(
                "Packet violation warning sent from client ({}): type={:?}, severity={:?}, packet_id={}, context={}",
                crate::privacy::runtime_detail(&session.bedrock_username()),
                packet.violation_type,
                packet.severity,
                packet.packet_id,
                crate::privacy::runtime_detail(&packet.context)
            ));
            return;
        }

        let mut message = packet.context;
        if message.chars().count() > 100 {
            message = message.chars().take(97).collect::<String>() + "...";
        }
        let message = sanitize(&message);

        logger.warning(&format!(
            "Received packet violation warning (type: {:?}, severity: {:?}, packetCauseId: {}) from client ({}): {}! Enable debug mode for the full message (up to 1 KiB).",
            packet.violation_type,
            packet.severity,
            packet.packet_id,
            crate::privacy::runtime_detail(&session.bedrock_username()),
            crate::privacy::runtime_detail(&message)
        ));
        session.telemetry().ends_because(EndReason::ClientError);
        session.disconnect("An error occurred! Please contact an administrator.");
    }
}

/// Strips the Minecraft color-code escape sequences (`§` + following char) and any
/// non-printable-ASCII characters from a client-controlled message before logging it.
fn sanitize(message: &str) -> String {
    let mut output = String::with_capacity(message.len());
    let mut chars = message.chars();
    while let Some(c) = chars.next() {
        if c == '\u{00A7}' {
            // ChatColor.ESCAPE - also consume the following format character
            chars.next();
            continue;
        }
        if ('\u{0020}'..='\u{007E}').contains(&c) {
            output.push(c);
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_strips_color_codes() {
        assert_eq!(sanitize("\u{00A7}chello"), "hello");
    }

    #[test]
    fn test_sanitize_strips_non_printable() {
        assert_eq!(sanitize("a\nb\tc"), "abc");
    }

    #[test]
    fn test_sanitize_keeps_printable_ascii() {
        assert_eq!(sanitize("Hello, world! 123"), "Hello, world! 123");
    }
}
