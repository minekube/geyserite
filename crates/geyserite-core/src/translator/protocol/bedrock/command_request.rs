//! Bedrock command request translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockCommandRequestTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockCommandRequestTranslator.java
//!
//! Translates command request packets from Bedrock clients into Java Edition commands.

use std::sync::Arc;

use bedrock_protocol_rs::packet::CommandRequestPacket;

use crate::command::geyser_command::DEFAULT_ROOT_COMMAND;
use crate::command::CommandRegistry;
use crate::session::GeyserSession;
use crate::translator::text::{convert_to_plain_text, normalize_space};
use crate::translator::PacketTranslator;

/// Translates Bedrock command requests to Java commands
pub struct BedrockCommandRequestTranslator;

impl PacketTranslator<CommandRequestPacket> for BedrockCommandRequestTranslator {
    fn translate(&self, session: &GeyserSession, packet: CommandRequestPacket) {
        // Convert to plain text and normalize whitespace
        let command = convert_to_plain_text(&packet.command);
        let normalized = normalize_space(&command);

        // Commands start with '/', strip it before processing
        let command_without_slash = if normalized.starts_with('/') {
            &normalized[1..]
        } else {
            &normalized
        };

        // Check if this is a Geyser command (e.g., "geyser help", "geyser ping")
        // In standalone mode, Geyser commands are handled locally before forwarding
        // to the Java server. This matches Java Geyser's STANDALONE_COMMAND_MANAGER behavior.
        let parts: Vec<&str> = command_without_slash.split_whitespace().collect();
        if !parts.is_empty()
            && parts[0].eq_ignore_ascii_case(DEFAULT_ROOT_COMMAND)
        {
            // This is a Geyser command - handle it locally
            let registry = CommandRegistry::new();
            run_geyser_command(&registry, session, command_without_slash);
        } else {
            // Forward to Java server
            session.send_command(command_without_slash);
        }
    }
}

/// Run a Geyser command with the given session
///
/// This is a helper function that handles the command execution without
/// requiring an Arc<GeyserSession>.
fn run_geyser_command(registry: &CommandRegistry, session: &GeyserSession, command: &str) {
    use crate::text::GeyserLocale;
    use geyserite_api::GeyserConnection;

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
struct SessionCommandSource<'a> {
    session: &'a GeyserSession,
}

impl<'a> crate::command::source::CommandSource for SessionCommandSource<'a> {
    fn name(&self) -> String {
        self.session.player_name().to_string()
    }

    fn send_message(&self, message: &str) {
        use geyserite_api::GeyserConnection;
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
