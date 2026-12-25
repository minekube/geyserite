//! Ported from: org/geysermc/geyser/command/defaults/NetherNetCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/NetherNetCommand.java
//!
//! The parts about the external signaling service answer that it isn't running, as Geyserite cannot
//! use it yet.

use std::net::SocketAddr;
use std::sync::Arc;

use geyserite_api::TriState;

use crate::command::{Argument, ArgumentKind, Arguments, CommandContext, GeyserCommand};
use crate::geyser::Geyser;
use crate::network::nethernet_connection_stats::{details, summary};
use crate::session::GeyserSession;

const SUBCOMMANDS: &[(&str, Option<Argument>)] = &[
    ("status", Some(Argument { name: "arguments", required: false, kind: ArgumentKind::Text })),
    ("action", None),
    ("diagnostics", None),
    ("advertised", None),
    ("stats", Some(Argument { name: "player", required: false, kind: ArgumentKind::Word })),
];

pub fn command() -> GeyserCommand {
    GeyserCommand::new(
        "nethernet",
        "Shows NetherNet signaling status and diagnostics",
        "geyser.command.nethernet",
        Some(TriState::NotSet),
        execute,
    )
    .arguments(Arguments::Subcommands(SUBCOMMANDS))
}

fn execute(context: &CommandContext) {
    let source = context.source;
    let Some(subcommand) = context.subcommand else {
        source.send_message("Usage: geyser nethernet <status | action | diagnostics | advertised | stats>");
        return;
    };
    if !source.is_console() {
        source.send_message("This operation requires the server console.");
        return;
    }
    let Some(nethernet) = Geyser::instance().nethernet() else {
        source.send_message("NetherNet is not running.");
        return;
    };
    match subcommand {
        "status" if context.argument.is_empty() => {
            let status = Geyser::instance().server_status(SocketAddr::from(([127, 0, 0, 1], 0)));
            source.send_message(&status.to_json());
        }
        "advertised" => {
            source.send_message(&builtin_advertised(&nethernet.advertised, nethernet.stun, &nethernet.discovered()));
        }
        "stats" => {
            for line in stats(&Geyser::instance().session_manager().all_sessions(), context.argument) {
                source.send_message(&line);
            }
        }
        _ => source.send_message("Provider is not running."),
    }
}

/// How the connection of each NetherNet player is doing: a line each, or everything for one player.
fn stats(sessions: &[Arc<GeyserSession>], player: &str) -> Vec<String> {
    let mut found = Vec::new();
    for session in sessions {
        let name = session.bedrock_username();
        if !player.is_empty() && !name.eq_ignore_ascii_case(player) {
            continue;
        }
        let Some(stats) = session.upstream().read().connection().nethernet_stats() else { continue };
        found.push(if player.is_empty() { summary(&name, &stats) } else { details(&name, &stats) });
    }
    if found.is_empty() {
        found.push(if player.is_empty() {
            "No players are connected over NetherNet.".to_owned()
        } else {
            format!("{player} is not connected over NetherNet.")
        });
    }
    found
}

/// Without `configured` addresses, clients get the ones of this machine and what STUN `discovered`.
fn builtin_advertised(configured: &[SocketAddr], stun: bool, discovered: &[SocketAddr]) -> String {
    let join = |addresses: &[SocketAddr]| addresses.iter().map(SocketAddr::to_string).collect::<Vec<_>>().join(", ");
    if !configured.is_empty() {
        return format!("Built-in signaling advertises {}.", join(configured));
    }
    let own = "Built-in signaling advertises this machine's own addresses";
    if !stun {
        format!("{own}. STUN discovery is off.")
    } else if discovered.is_empty() {
        format!("{own}. STUN discovery has not found a public address yet.")
    } else {
        format!("{own}, and {} found with STUN.", join(discovered))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_what_players_are_told() {
        let address = |port| SocketAddr::from(([192, 0, 2, 1], port));
        assert_eq!(
            builtin_advertised(&[address(1), address(2)], false, &[]),
            "Built-in signaling advertises 192.0.2.1:1, 192.0.2.1:2."
        );
        let own = |stun, discovered: &[_]| builtin_advertised(&[], stun, discovered);
        assert!(own(false, &[]).ends_with("own addresses. STUN discovery is off."));
        assert!(own(true, &[]).ends_with("own addresses. STUN discovery has not found a public address yet."));
        assert!(own(true, &[address(3)]).ends_with("own addresses, and 192.0.2.1:3 found with STUN."));
    }

    #[tokio::test]
    async fn only_counts_players_on_nethernet() {
        // This one is on RakNet
        let session = Arc::new(GeyserSession::for_test().await);
        assert_eq!(stats(&[session.clone()], ""), ["No players are connected over NetherNet."]);
        assert_eq!(stats(&[session], "Steve"), ["Steve is not connected over NetherNet."]);
    }
}
