//! Bedrock command request translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockCommandRequestTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockCommandRequestTranslator.java
//!
//! Translates command request packets from Bedrock clients into Java Edition commands.

use bedrock_protocol_rs::packet::CommandRequestPacket;

use crate::session::GeyserSession;
use crate::translator::text::{convert_incoming_to_plain_text, normalize_space};
use crate::translator::PacketTranslator;

/// Translates Bedrock command requests to Java commands
pub struct BedrockCommandRequestTranslator;

impl PacketTranslator<CommandRequestPacket> for BedrockCommandRequestTranslator {
    fn translate(&self, session: &GeyserSession, packet: CommandRequestPacket) {
        let Some(command) = validated_command_request(&packet.command) else {
            return;
        };
        let command_without_slash = &command[1..];
        session.send_command(command_without_slash);
    }
}

/// Apply the same normalization and command validation as Java's text packet path.
fn validated_command_request(raw_command: &str) -> Option<String> {
    let command = convert_incoming_to_plain_text(&normalize_space(raw_command));
    if command.trim().is_empty() || !command.starts_with('/') {
        return None;
    }
    Some(command)
}

#[cfg(test)]
mod tests {
    use super::validated_command_request;

    #[test]
    fn normalizes_and_requires_a_leading_slash() {
        assert_eq!(
            validated_command_request("  /say   hello  "),
            Some("/say hello".to_string())
        );
        assert_eq!(validated_command_request("say hello"), None);
        assert_eq!(validated_command_request("   \t  "), None);
    }

    #[test]
    fn strips_blocked_legacy_codes_after_normalizing() {
        assert_eq!(
            validated_command_request("  §a/say   hello  "),
            Some("/say hello".to_string())
        );
    }

    #[test]
    fn fixed_marker_command_remains_a_java_command_without_its_slash() {
        let command = validated_command_request("/geyseritee2e marker-v1").unwrap();
        assert_eq!(&command[1..], "geyseritee2e marker-v1");
    }
}
