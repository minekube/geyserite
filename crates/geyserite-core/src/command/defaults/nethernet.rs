//! Ported from: org/geysermc/geyser/command/defaults/NetherNetCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/NetherNetCommand.java
//!
//! The parts about the external signaling service answer that it isn't running, as Geyserite cannot
//! use it. There are no `stats` of connections either, the WebRTC library doesn't tell them.

use std::net::SocketAddr;

use geyserite_api::TriState;

use crate::command::{Argument, ArgumentKind, Arguments, CommandContext, GeyserCommand};
use crate::geyser::Geyser;
use crate::network::NetherNetInfo;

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
        "advertised" => source.send_message(&builtin_advertised(&nethernet)),
        "stats" => source.send_message("Geyserite cannot measure NetherNet connections."),
        _ => source.send_message("Provider is not running."),
    }
}

fn builtin_advertised(nethernet: &NetherNetInfo) -> String {
    if nethernet.advertised.is_empty() {
        "Built-in signaling advertises this machine's own addresses. STUN discovery is off.".to_owned()
    } else {
        let addresses: Vec<String> = nethernet.advertised.iter().map(SocketAddr::to_string).collect();
        format!("Built-in signaling advertises {}.", addresses.join(", "))
    }
}
