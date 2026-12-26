//! What a Bedrock client sees of this server before it joins.
//!
//! Ported from: org/geysermc/geyser/network/BedrockPingHandler.java
//! Ported from: org/geysermc/geyser/network/bedrock/raknet/RakPingHandler.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/BedrockPingHandler.java

use std::net::SocketAddr;
use std::sync::LazyLock;

use bedrock_protocol_rs::network::nethernet::ServerStatus;
use geyserite_api::{EventBus, GeyserBedrockPingEvent};
use tracing::debug;

use super::protocol::{DEFAULT_BEDROCK_PROTOCOL, DEFAULT_BEDROCK_VERSION};
use crate::command::connection_test_motd;
use crate::config::GeyserConfig;
use crate::constants::NAME;
use crate::event::GeyserEventBus;
use crate::geyser::Geyser;
use crate::ping::GeyserPingInfo;
use crate::text::GeyserLocale;
use crate::translator::text::convert_to_plain_text_lenient;

/// The MOTD, sub-MOTD and Minecraft version combined cannot reach this length.
const MAGIC_RAKNET_LENGTH: usize = 338;

/// Whether the debug log mentions pings, which come all the time. The system property
/// `Geyser.PrintPingsInDebugMode` in Java.
static PRINT_DEBUG_PINGS: LazyLock<bool> = LazyLock::new(|| {
    std::env::var("GEYSER_PRINT_PINGS_IN_DEBUG_MODE").map_or(true, |value| value.eq_ignore_ascii_case("true"))
});

/// The answer to a ping of this client.
pub(crate) fn on_query(geyser: &Geyser, address: SocketAddr) -> ServerStatus {
    let config = geyser.config();
    if config.debug_mode && *PRINT_DEBUG_PINGS {
        let address = geyser.privacy_policy().address(address).to_string();
        debug!("{}", GeyserLocale::get_locale_string_log_args("geyser.network.pinged", &[&address]));
    }
    let players = geyser.session_manager().session_count();
    let ping = geyser.ping_information();
    let status = status(&config, ping.as_ref(), players, address, geyser.event_bus());
    match connection_test_motd() {
        // We want to verify we are connecting to the right server through the MOTD
        Some(motd) => ServerStatus { motd, sub_motd: NAME.to_owned(), ..status },
        None => status,
    }
}

fn status(
    config: &GeyserConfig,
    ping: Option<&GeyserPingInfo>,
    players: usize,
    address: SocketAddr,
    events: &GeyserEventBus,
) -> ServerStatus {
    let options = &config.motd;
    let mut motd = options.primary_motd.clone();
    let mut sub_motd = options.secondary_motd.clone();
    if let Some(description) =
        ping.and_then(|ping| ping.description.as_ref()).filter(|_| options.passthrough_motd)
    {
        let text = convert_to_plain_text_lenient(description, &GeyserLocale::get_default_locale());
        let mut lines = text.trim_end_matches('\n').split('\n');
        if let Some(first) = lines.next() {
            motd = first.trim().to_owned();
        }
        if let Some(second) = lines.next() {
            sub_motd = second.trim().to_owned();
        }
    }
    let (count, max) = match ping.and_then(|ping| ping.players).filter(|_| options.passthrough_player_counts) {
        Some(java) => (java.online, java.max),
        None => (i32::try_from(players).unwrap_or(i32::MAX), options.max_players),
    };

    let mut event = GeyserBedrockPingEvent::new(address, motd, sub_motd, count, max);
    events.fire(&mut event);

    let mut motd = shown(event.primary_motd());
    // Sub-MOTD cannot be empty as of 1.16.210.59
    let mut sub_motd = shown(event.secondary_motd());

    // The ping will not appear if the MOTD and sub-MOTD are of a certain length
    let room = MAGIC_RAKNET_LENGTH - DEFAULT_BEDROCK_VERSION.len();
    if motd.len() + sub_motd.len() > room {
        // Shorten the sub-MOTD first since that only appears locally
        if sub_motd.len() > NAME.len() {
            sub_motd = NAME.to_owned();
        }
        motd.truncate(motd.floor_char_boundary(room - sub_motd.len()));
    }

    let players = event.player_count().max(0) as u32;
    ServerStatus {
        motd,
        sub_motd,
        protocol: DEFAULT_BEDROCK_PROTOCOL,
        version: DEFAULT_BEDROCK_VERSION.to_owned(),
        players,
        // Bedrock will not even attempt a connection if the client thinks the server is full
        max_players: (event.max_player_count().max(0) as u32).max(players.saturating_add(1)),
        // Tells clients signed in to no Xbox account whether they may join
        self_signed_auth: !config.advanced.bedrock.validate_bedrock_login,
    }
}

fn shown(motd: &str) -> String {
    if motd.trim().is_empty() {
        NAME.to_owned()
    } else {
        // https://github.com/GeyserMC/Geyser/issues/3388
        motd.replace(';', ":")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ping::Players;
    use geyserite_api::EventRegistrar;

    fn config(motd: &str, sub_motd: &str) -> GeyserConfig {
        let mut config = GeyserConfig::default();
        config.motd.primary_motd = motd.to_owned();
        config.motd.secondary_motd = sub_motd.to_owned();
        config.motd.max_players = 2;
        config
    }

    fn query(config: &GeyserConfig, ping: Option<GeyserPingInfo>, players: usize) -> ServerStatus {
        status(config, ping.as_ref(), players, SocketAddr::from(([127, 0, 0, 1], 1)), &GeyserEventBus::new())
    }

    fn lines(status: &ServerStatus) -> (&str, &str) {
        (&status.motd, &status.sub_motd)
    }

    #[test]
    fn never_looks_full_and_never_has_an_empty_line() {
        let status = query(&config("a;b", " "), None, 2);
        assert_eq!(lines(&status), ("a:b", NAME));
        assert_eq!((status.players, status.max_players), (2, 3));
        assert!(!status.self_signed_auth);
        assert_eq!(query(&config("a", "b"), None, 1).max_players, 2);
        let mut negative = config("a", "b");
        negative.motd.max_players = -1;
        assert_eq!(query(&negative, None, 1).max_players, 2);
    }

    #[test]
    fn passes_through_what_the_config_says() {
        let java = |description: &str| {
            Some(GeyserPingInfo {
                description: Some(description.to_owned()),
                players: Some(Players { online: 7, max: 50 }),
            })
        };
        let mut config = config("own", "own sub");
        let status = query(&config, java(r#"{"text":"  Java ","extra":[{"text":"server\n  §cSecond"}]}"#), 1);
        assert_eq!(lines(&status), ("Java server", "§cSecond"));
        assert_eq!((status.players, status.max_players), (7, 50));

        // Without a second line, the own one stays
        assert_eq!(lines(&query(&config, java("§aOnly§r one"), 1)), ("Only one", "own sub"));

        config.motd.passthrough_motd = false;
        config.motd.passthrough_player_counts = false;
        let status = query(&config, java("Java"), 1);
        assert_eq!(lines(&status), ("own", "own sub"));
        assert_eq!((status.players, status.max_players), (1, 2));
    }

    /// The MOTD after a Java server answered with a description. It is made on a thread with as much
    /// stack as those of tokio have.
    fn passed_through(description: serde_json::Value) -> String {
        let answer = serde_json::json!({ "description": description }).to_string();
        let query = move || query(&config("own", "own sub"), serde_json::from_str(&answer).unwrap(), 1).motd;
        std::thread::Builder::new().stack_size(2 * 1024 * 1024).spawn(query).unwrap().join().unwrap()
    }

    #[test]
    fn many_decorations_of_a_java_server_do_not_end_the_process() {
        let length = MAGIC_RAKNET_LENGTH - DEFAULT_BEDROCK_VERSION.len() - "own sub".len();
        assert_eq!(passed_through("§la".repeat(500).into()), "a".repeat(length));
        assert_eq!(passed_through("§la".repeat(100_000).into()), NAME);
    }

    #[test]
    fn a_small_description_does_not_become_endless() {
        // Every level shows the next one twice
        let text = (0..45).fold("a".into(), |inner: serde_json::Value, _| {
            serde_json::json!({"translate": "no.key", "fallback": "%1$s%1$s", "with": [inner]})
        });
        let length = MAGIC_RAKNET_LENGTH - DEFAULT_BEDROCK_VERSION.len() - "own sub".len();
        assert_eq!(passed_through(text), "a".repeat(length));
    }

    #[test]
    fn extensions_can_change_it() {
        let events = GeyserEventBus::new();
        events.subscribe(|event: &mut GeyserBedrockPingEvent| {
            event.set_primary_motd("from; the event");
            event.set_player_count(12);
            event.set_max_player_count(5);
        });
        let status = status(&config("a", "b"), None, 0, SocketAddr::from(([127, 0, 0, 1], 1)), &events);
        assert_eq!(lines(&status), ("from: the event", "b"));
        assert_eq!((status.players, status.max_players), (12, 13));
    }

    #[test]
    fn shortens_what_would_not_appear() {
        let room = MAGIC_RAKNET_LENGTH - DEFAULT_BEDROCK_VERSION.len();
        assert_eq!(lines(&query(&config("motd", &"s".repeat(room)), None, 0)), ("motd", NAME));

        let long = query(&config(&"ä".repeat(room), "sub"), None, 0);
        assert_eq!(long.sub_motd, "sub");
        assert!(long.motd.len() <= room - 3 && long.motd.len() > room - 6);
        assert!(long.motd.chars().all(|letter| letter == 'ä'));
    }
}
