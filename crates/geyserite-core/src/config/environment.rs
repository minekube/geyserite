//! Overrides config values with environment variables, e.g. `bedrock.port` with
//! `GEYSER_BEDROCK_PORT`. List values are comma-separated.
//!
//! Ported from: org/geysermc/geyser/configuration/EnvironmentOverrides.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/configuration/EnvironmentOverrides.java

use std::collections::BTreeMap;

use serde_yaml::Value;
use tracing::{info, warn};

const PREFIX: &str = "GEYSER";
const CONFIG_VERSION_KEY: &str = "GEYSER_CONFIG_VERSION";
/// Environment variables Geyser reads directly rather than as config overrides.
const NON_CONFIG_KEYS: [&str; 20] = [
    "GEYSER_ADDITIONAL_HEADERS",
    "GEYSER_ADVERTISE_ADDRESSES",
    "GEYSER_HIDE_PROXY_PROTOCOL_WARNINGS",
    "GEYSER_MAX_CONNECTIONS_PER_ADDRESS",
    "GEYSER_MEMORY_FILE",
    "GEYSER_MEMORY_LIMIT",
    "GEYSER_NETHERNET_LOG_LEVEL",
    "GEYSER_NO_PLAYER_LIST_PS",
    "GEYSER_OOM_SCORE_ADJ",
    "GEYSER_PRINT_PINGS_IN_DEBUG_MODE",
    "GEYSER_PROFILING_PORT",
    "GEYSER_RAKNET_PORT",
    "GEYSER_RAK_GLOBAL_PACKET_LIMIT",
    "GEYSER_RAK_PACKET_LIMIT",
    "GEYSER_RAK_RATE_LIMITING_DISABLED",
    "GEYSER_RAK_SEND_COOKIE",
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

/// Applies `environment` and returns the variables that name no option.
pub(super) fn apply(root: &mut Value, environment: impl Iterator<Item = (String, String)>) -> Vec<String> {
    let mut remaining: BTreeMap<String, String> = environment
        .filter(|(key, _)| key.starts_with("GEYSER_") && !NON_CONFIG_KEYS.contains(&key.as_str()))
        .collect();
    // The config version is only read by migrations, which have already run at this point
    if remaining.remove(CONFIG_VERSION_KEY).is_some() {
        warn!("The config version cannot be set via environment variables; ignoring {CONFIG_VERSION_KEY}");
    }
    visit(root, PREFIX, &mut remaining);
    remaining.retain(|key, _| !PLUGIN_KEYS.contains(&key.as_str()));
    remaining.into_keys().collect()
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
