//! Overrides config values with environment variables, e.g. `bedrock.port` with
//! `GEYSER_BEDROCK_PORT`. List values are comma-separated.
//!
//! Ported from: org/geysermc/geyser/configuration/EnvironmentOverrides.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/configuration/EnvironmentOverrides.java

use std::collections::BTreeMap;

use serde_yaml::Value;
use tracing::{debug, info, warn};

const PREFIX: &str = "GEYSER";
const CONFIG_VERSION_KEY: &str = "GEYSER_CONFIG_VERSION";
/// Environment variables Geyser reads directly rather than as config overrides.
const NON_CONFIG_KEYS: [&str; 30] = [
    "GEYSER_ADDITIONAL_HEADERS",
    "GEYSER_ADVERTISE_ADDRESSES",
    "GEYSER_DEBUG_TEXT_DISPLAYS",
    "GEYSER_HIDE_PROXY_PROTOCOL_WARNINGS",
    "GEYSER_LISTEN_COUNT",
    "GEYSER_MAX_CONNECTIONS_PER_ADDRESS",
    "GEYSER_MEMORY_FILE",
    "GEYSER_MEMORY_LIMIT",
    "GEYSER_MICROSOFT_LOGIN_THREADS",
    "GEYSER_NETHERNET_LOG_LEVEL",
    "GEYSER_NO_PLAYER_LIST_PS",
    "GEYSER_OOM_SCORE_ADJ",
    "GEYSER_PRINT_ENTITY_SPAWN_DEBUG",
    "GEYSER_PRINT_PINGS_IN_DEBUG_MODE",
    "GEYSER_PRINT_SECURE_CHAT_INFORMATION",
    "GEYSER_PROFILING_PORT",
    "GEYSER_RAKNET_PORT",
    "GEYSER_RAK_GLOBAL_PACKET_LIMIT",
    "GEYSER_RAK_PACKET_LIMIT",
    "GEYSER_RAK_RATE_LIMITING_DISABLED",
    "GEYSER_RAK_SEND_COOKIE",
    "GEYSER_SHOW_CHUNK_HEIGHT_WARNING_LOGS",
    "GEYSER_SHOW_PLAYER_LIST_LOGS",
    "GEYSER_SHOW_RESOURCE_PACK_LENGTH_WARNING",
    "GEYSER_SHOW_SCOREBOARD_LOGS",
    "GEYSER_SIGNALING_ADDRESS",
    "GEYSER_SIGNALING_PORT",
    "GEYSER_STUN_SERVERS",
    "GEYSER_TRUSTED_PROXIES_FETCH",
    "GEYSER_VALIDATE_DECOMPRESSION",
];
/// Options that exist, just not in Standalone.
const PLUGIN_KEYS: [&str; 5] = [
    "GEYSER_BEDROCK_CLONE_REMOTE_PORT",
    "GEYSER_MOTD_INTEGRATED_PING_PASSTHROUGH",
    "GEYSER_ADVANCED_JAVA_BUNGEE_LISTENER",
    "GEYSER_ADVANCED_JAVA_USE_DIRECT_CONNECTION",
    "GEYSER_ADVANCED_JAVA_DISABLE_COMPRESSION",
];

/// The environment variable that stands for a system property of Java, such as `GEYSER_STUN_SERVERS` for
/// `geyserStunServers`. Not for the properties that set an option of the config.
pub fn variable_of_property(property: &str) -> Option<&'static str> {
    let letters = |name: &str| name.replace(['.', '_'], "").to_lowercase();
    NON_CONFIG_KEYS.into_iter().find(|variable| letters(variable) == letters(property))
}

/// Whether something is on that is a system property in Java, such as `Geyser.ShowScoreboardLogs`.
/// Anything but "true" turns it off.
pub(crate) fn is_on(variable: &'static str, default: bool) -> bool {
    debug_assert!(NON_CONFIG_KEYS.contains(&variable), "{variable} would count as an option of the config");
    reads_as_on(std::env::var(variable).ok().as_deref(), default)
}

pub(super) fn reads_as_on(value: Option<&str>, default: bool) -> bool {
    value.map_or(default, |value| value.eq_ignore_ascii_case("true"))
}

/// Applies `environment` and returns the variables that name no option.
pub(super) fn apply(root: &mut Value, environment: impl Iterator<Item = (String, String)>) -> Vec<String> {
    let mut remaining: BTreeMap<String, String> = environment
        .filter(|(key, _)| key.starts_with("GEYSER_") && !NON_CONFIG_KEYS.contains(&key.as_str()))
        .filter(|(key, value)| !is_address_from_kubernetes(key, value))
        .collect();
    // The config version is only read by migrations, which have already run at this point
    if remaining.remove(CONFIG_VERSION_KEY).is_some() {
        warn!("The config version cannot be set via environment variables; ignoring {CONFIG_VERSION_KEY}");
    }
    visit(root, PREFIX, &mut remaining);
    remaining.retain(|key, _| !PLUGIN_KEYS.contains(&key.as_str()) && !is_of_a_service(key));
    remaining.into_keys().collect()
}

/// Kubernetes sets variables for every Service, such as `GEYSER_BEDROCK_PORT=tcp://10.96.0.7:19132` for
/// one that is called "geyser-bedrock".
fn is_address_from_kubernetes(key: &str, value: &str) -> bool {
    let is_address = ["tcp://", "udp://", "sctp://"].iter().any(|scheme| value.starts_with(scheme));
    if is_address {
        debug!("Ignoring {key}, which Kubernetes has set for a Service");
    }
    is_address
}

/// The other variables for such a Service, such as `GEYSER_BEDROCK_SERVICE_HOST` and
/// `GEYSER_BEDROCK_PORT_19132_TCP_PROTO`.
fn is_of_a_service(key: &str) -> bool {
    let numbered = key.split_once("_PORT_").is_some_and(|(_, port)| port.starts_with(|c: char| c.is_ascii_digit()));
    numbered || key.contains("_SERVICE_HOST") || key.contains("_SERVICE_PORT")
}

fn visit(node: &mut Value, key: &str, remaining: &mut BTreeMap<String, String>) {
    if let Value::Mapping(section) = node {
        for (name, option) in section.iter_mut() {
            if let Some(name) = name.as_str() {
                visit(option, &format!("{key}_{}", name.replace('-', "_").to_uppercase()), remaining);
            }
        }
        return;
    }
    let Some(value) = remaining.remove(key) else { return };
    *node = if node.is_sequence() {
        value.split(',').map(str::trim).filter(|entry| !entry.is_empty()).collect::<Vec<_>>().into()
    } else {
        // The loader converts it to the type of the option
        value.into()
    };
    info!("Config option set from environment variable {key}");
}
