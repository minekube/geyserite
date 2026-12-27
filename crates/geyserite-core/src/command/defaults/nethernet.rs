//! Ported from: org/geysermc/geyser/command/defaults/NetherNetCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/NetherNetCommand.java

use std::net::SocketAddr;
use std::sync::Arc;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use bedrock_protocol_rs::network::external_signaling::{ListedStatus, PublishedEndpoints};
use geyserite_api::{SignalingMode, TriState};
use serde_json::json;

use crate::command::{Argument, ArgumentKind, Arguments, CommandContext, GeyserCommand};
use crate::geyser::Geyser;
use crate::network::nethernet_connection_stats::{details, summary};
use crate::network::ExternalSignaling;
use crate::session::GeyserSession;

const NOT_RUNNING: &str = "Provider is not running.";
/// The longest status somebody can set, in characters of the command.
const MAX_STATUS: usize = 4096;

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
    let external = &nethernet.external;
    match subcommand {
        "status" => {
            let answer = status(external, context.argument, || external.status(Geyser::instance()));
            source.send_message(&answer);
        }
        "action" => match external.client() {
            Some(client) => {
                let (source, external) = (source.clone(), external.clone());
                tokio::spawn(async move {
                    let message = match client.operator_action().await {
                        Ok(action) => match external.store_operator_action(action.as_ref()) {
                            Ok(Some(message)) => message,
                            Ok(None) => "The signaling service has no link for you right now.".to_owned(),
                            Err(error) => format!("Could not keep the link in a file: {error}"),
                        },
                        Err(failure) => format!("Could not get a link from the signaling service: {failure}"),
                    };
                    source.send_message(&message);
                });
            }
            None => source.send_message(NOT_RUNNING),
        },
        "diagnostics" => match external.client() {
            Some(client) => {
                if let Some(diagnostics) = client.diagnostics() {
                    source.send_message(&diagnostics.to_string());
                }
                source.send_message(&json!({ "droppedGameOutcomeEvents": external.dropped_outcomes() }).to_string());
                let source = source.clone();
                tokio::spawn(async move {
                    let answer = client.refresh().await;
                    source.send_message(&answer.map_or_else(|failure| failure.to_string(), |ready| ready.to_string()));
                });
            }
            None => source.send_message(NOT_RUNNING),
        },
        "advertised" => {
            let mode = Geyser::current_config().bedrock.signaling.mode;
            if let Some(builtin) = &nethernet.builtin {
                source.send_message(&builtin_advertised(&builtin.advertised, builtin.stun, &builtin.discovered()));
            } else if mode != SignalingMode::Nxs {
                source.send_message("Built-in signaling is not running.");
            }
            if let Some(published) = external.published() {
                source.send_message(&nxs_published(published.endpoints.as_ref()));
            } else if mode != SignalingMode::Builtin {
                source.send_message("External signaling is not running.");
            }
        }
        "stats" => {
            for line in stats(&Geyser::instance().session_manager().all_sessions(), context.argument) {
                source.send_message(&line);
            }
        }
        _ => unreachable!("the registry only knows {SUBCOMMANDS:?}"),
    }
}

/// Shows what server lists show, or changes it.
fn status(
    external: &ExternalSignaling,
    argument: &str,
    current: impl FnOnce() -> Result<ListedStatus, String>,
) -> String {
    let arguments: Vec<&str> = argument.split_whitespace().collect();
    let answer = match arguments[..] {
        [] => current().map(|status| status.to_json().to_string()),
        ["automatic"] => {
            external.force_status(None);
            Ok("Automatic Geyser status restored.".to_owned())
        }
        ["set", snapshot] if snapshot.len() <= MAX_STATUS => snapshot_of(snapshot).map(|status| {
            external.force_status(Some(status));
            "Complete provider status queued.".to_owned()
        }),
        _ => Ok("Usage: geyser nethernet status [automatic | set <base64url JSON snapshot>]".to_owned()),
    };
    answer.unwrap_or_else(|_| "Invalid complete server status snapshot.".to_owned())
}

fn snapshot_of(encoded: &str) -> Result<ListedStatus, String> {
    let json = URL_SAFE_NO_PAD.decode(encoded.trim_end_matches('=')).map_err(|error| error.to_string())?;
    ListedStatus::read(&String::from_utf8_lossy(&json))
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

fn join(addresses: &[SocketAddr]) -> String {
    addresses.iter().map(SocketAddr::to_string).collect::<Vec<_>>().join(", ")
}

/// Without `configured` addresses, clients get the ones of this machine and what STUN `discovered`.
fn builtin_advertised(configured: &[SocketAddr], stun: bool, discovered: &[SocketAddr]) -> String {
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

fn nxs_published(published: Option<&PublishedEndpoints>) -> String {
    let Some(PublishedEndpoints { endpoints, assisted_families }) = published else {
        return "External signaling has no addresses confirmed by the service right now.".to_owned();
    };
    let addresses = if endpoints.is_empty() { "no addresses".to_owned() } else { join(endpoints) };
    let message = format!("External signaling publishes {addresses}.");
    if assisted_families.is_empty() {
        return message;
    }
    let mut families: Vec<String> = assisted_families.iter().map(|family| format!("IPv{}", family.number())).collect();
    families.sort();
    format!("{message} Assisted joins are offered over {}.", families.join(" and "))
}

/// Ported from: org/geysermc/geyser/command/defaults/NetherNetCommandTest.java
#[cfg(test)]
mod tests {
    use base64::engine::general_purpose::URL_SAFE;
    use bedrock_protocol_rs::network::external_signaling::Family;

    use super::*;

    #[test]
    fn lists_what_the_service_confirmed() {
        let endpoints = ["198.51.100.1:19132".parse().unwrap(), "[2001:db8::1]:19133".parse().unwrap()];
        let published = |endpoints: &[SocketAddr], families: &[Family]| {
            let published = PublishedEndpoints { endpoints: endpoints.to_vec(), assisted_families: families.to_vec() };
            nxs_published(Some(&published))
        };
        assert_eq!(
            published(&endpoints, &[Family::V6, Family::V4]),
            "External signaling publishes 198.51.100.1:19132, [2001:db8::1]:19133. Assisted joins are offered over IPv4 \
             and IPv6."
        );
        assert_eq!(published(&endpoints[..1], &[]), "External signaling publishes 198.51.100.1:19132.");
        assert_eq!(published(&[], &[]), "External signaling publishes no addresses.");
        assert_eq!(nxs_published(None), "External signaling has no addresses confirmed by the service right now.");
    }

    #[test]
    fn a_status_can_be_set_and_reset() {
        let external = ExternalSignaling::new("/nowhere".into());
        let automatic = || ListedStatus::new("Geyser".to_owned(), "world".to_owned(), 20, 0);
        let run = |argument: &str| status(&external, argument, || external.forced_status().map_or_else(automatic, Ok));
        let automatic = r#"{"gameType":0,"level":"world","maxPlayerCount":20,"name":"Geyser"}"#;
        assert_eq!(run(""), automatic);

        let encode = |json: &str| format!("set {}", URL_SAFE_NO_PAD.encode(json));
        let set = r#"{"gameType":1,"level":"","maxPlayerCount":5,"name":"Mine"}"#;
        assert_eq!(run(&encode(set)), "Complete provider status queued.");
        assert_eq!(run(""), set);
        // With padding, too
        let padded = format!("set {}", URL_SAFE.encode(set));
        assert!(padded.ends_with('='));
        assert_eq!(run(&padded), "Complete provider status queued.");

        for invalid in ["set %", &encode("{}"), &encode(&set.replace("Mine", "")), &encode(&set.replace("1,", "3,"))] {
            assert_eq!(run(invalid), "Invalid complete server status snapshot.", "{invalid}");
        }
        for unknown in ["set", "reset", "automatic now", &format!("set {}", "a".repeat(4097))] {
            assert!(run(unknown).starts_with("Usage: geyser nethernet status ["), "{unknown}");
        }
        assert_eq!(run(""), set, "nothing of that changed it");
        assert_eq!(run("automatic"), "Automatic Geyser status restored.");
        assert_eq!(run(""), automatic);
    }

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
        assert_eq!(stats(std::slice::from_ref(&session), ""), ["No players are connected over NetherNet."]);
        assert_eq!(stats(&[session], "Steve"), ["Steve is not connected over NetherNet."]);
    }
}
