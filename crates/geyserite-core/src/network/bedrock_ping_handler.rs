//! What a Bedrock client sees of this server before it joins.
//!
//! Ported from: org/geysermc/geyser/network/BedrockPingHandler.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/BedrockPingHandler.java
//!
//! Answers NetherNet pings only. rak-rs answers RakNet pings itself, from what the listener was
//! created with. As there, nothing is passed through from the Java server yet, and
//! `GeyserBedrockPingEvent` is not fired.

use bedrock_protocol_rs::network::nethernet::ServerStatus;

use super::protocol::{DEFAULT_BEDROCK_PROTOCOL, DEFAULT_BEDROCK_VERSION};
use super::server::SERVER_NAME;
use crate::config::GeyserConfig;

/// The MOTD, sub-MOTD and Minecraft version combined cannot reach this length.
const MAGIC_RAKNET_LENGTH: usize = 338;

/// The answer to a ping while `players` are online.
pub(super) fn on_query(config: &GeyserConfig, players: u32) -> ServerStatus {
    let mut motd = shown(&config.bedrock.motd1);
    // Sub-MOTD cannot be empty as of 1.16.210.59
    let mut sub_motd = shown(&config.bedrock.motd2);

    // The ping will not appear if the MOTD and sub-MOTD are of a certain length
    let room = MAGIC_RAKNET_LENGTH - DEFAULT_BEDROCK_VERSION.len();
    if motd.len() + sub_motd.len() > room {
        // Shorten the sub-MOTD first since that only appears locally
        if sub_motd.len() > SERVER_NAME.len() {
            sub_motd = SERVER_NAME.to_owned();
        }
        motd.truncate(motd.floor_char_boundary(room - sub_motd.len()));
    }

    ServerStatus {
        motd,
        sub_motd,
        protocol: DEFAULT_BEDROCK_PROTOCOL,
        version: DEFAULT_BEDROCK_VERSION.to_owned(),
        players,
        // Bedrock will not even attempt a connection if the client thinks the server is full
        max_players: config.motd.max_players.max(players.saturating_add(1)),
        // Tells clients signed in to no Xbox account whether they may join
        self_signed_auth: !config.advanced.bedrock.validate_bedrock_login,
    }
}

fn shown(motd: &str) -> String {
    if motd.trim().is_empty() {
        SERVER_NAME.to_owned()
    } else {
        // https://github.com/GeyserMC/Geyser/issues/3388
        motd.replace(';', ":")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(motd: &str, sub_motd: &str) -> GeyserConfig {
        let mut config = GeyserConfig::default();
        config.bedrock.motd1 = motd.to_owned();
        config.bedrock.motd2 = sub_motd.to_owned();
        config.motd.max_players = 2;
        config
    }

    #[test]
    fn never_looks_full_and_never_has_an_empty_line() {
        let status = on_query(&config("a;b", " "), 2);
        assert_eq!((status.motd.as_str(), status.sub_motd.as_str()), ("a:b", SERVER_NAME));
        assert_eq!((status.players, status.max_players), (2, 3));
        assert!(!status.self_signed_auth);
        assert_eq!(on_query(&config("a", "b"), 1).max_players, 2);
    }

    #[test]
    fn shortens_what_would_not_appear() {
        let room = MAGIC_RAKNET_LENGTH - DEFAULT_BEDROCK_VERSION.len();
        let long_sub = on_query(&config("motd", &"s".repeat(room)), 0);
        assert_eq!((long_sub.motd.as_str(), long_sub.sub_motd.as_str()), ("motd", SERVER_NAME));

        let long = on_query(&config(&"ä".repeat(room), "sub"), 0);
        assert_eq!(long.sub_motd, "sub");
        assert!(long.motd.len() <= room - 3 && long.motd.len() > room - 6);
        assert!(long.motd.chars().all(|letter| letter == 'ä'));
    }
}
