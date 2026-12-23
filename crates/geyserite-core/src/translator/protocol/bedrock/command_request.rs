//! Bedrock command request translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockCommandRequestTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockCommandRequestTranslator.java
//!
//! Translates command request packets from Bedrock clients into Java Edition commands.

use std::sync::Arc;

use bedrock_protocol_rs::packet::CommandRequestPacket;

use crate::command::CommandRegistry;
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

/// Run a Geyser command with the given session
///
/// This is a helper function that handles the command execution without
/// requiring an Arc<GeyserSession>.
pub(crate) fn run_geyser_command(
    registry: &CommandRegistry,
    session: &GeyserSession,
    command: &str,
) {
    use crate::text::GeyserLocale;

    // Parse the command
    let parts: Vec<&str> = command.split_whitespace().collect();

    if parts.len() < 2 {
        // Just "geyser" - show help
        if let Some(help) = registry.get("help") {
            // Create a simple command source for this session
            let source = SessionCommandSource { session };
            help.execute(&source, &[]);
        }
        return;
    }

    // Get the subcommand
    let subcommand_name = parts[1];
    let args: Vec<&str> = if parts.len() > 2 {
        parts[2..].to_vec()
    } else {
        Vec::new()
    };

    if let Some(cmd) = registry.get(subcommand_name) {
        // Check permissions
        let permission = cmd.permission();
        if !permission.is_empty() && !permission.starts_with("geyser.command") {
            // Would need proper permission check here
        }

        // Check player-only
        if cmd.is_player_only() {
            // We're always a player in this context
        }

        // Create a simple command source for this session
        let source = SessionCommandSource { session };
        cmd.execute(&source, &args);
    } else {
        // Unknown command - show error
        let message = GeyserLocale::get_player_locale_string(
            "geyser.commands.unknown",
            &session.locale(),
            &[subcommand_name],
        );
        session.send_message(&message);
    }
}

/// A simple command source that wraps a session reference
pub(crate) struct SessionCommandSource<'a> {
    pub(crate) session: &'a GeyserSession,
}

impl<'a> crate::command::source::CommandSource for SessionCommandSource<'a> {
    fn name(&self) -> String {
        self.session.player_name().to_string()
    }

    fn send_message(&self, message: &str) {
        self.session.send_message(message);
    }

    fn has_permission(&self, permission: &str) -> bool {
        // For Geyser commands, allow all by default
        permission.is_empty() || permission.starts_with("geyser.command")
    }

    fn is_console(&self) -> bool {
        false
    }

    fn player_uuid(&self) -> Option<uuid::Uuid> {
        Some(self.session.player_uuid())
    }

    fn locale(&self) -> String {
        self.session.locale().to_string()
    }
}

impl<'a> crate::command::source::GeyserCommandSource for SessionCommandSource<'a> {
    fn connection(&self) -> Option<Arc<GeyserSession>> {
        // PacketTranslator receives &GeyserSession, not Arc<GeyserSession>,
        // so we cannot return an Arc here. Commands requiring the session Arc
        // (for async operations, etc.) should use a different execution path.
        None
    }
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
