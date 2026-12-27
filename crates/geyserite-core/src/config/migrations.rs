//! Changes to configuration files written for older versions.
//!
//! Ported from: org/geysermc/geyser/configuration/ConfigMigrations.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/configuration/ConfigMigrations.java

use std::net::SocketAddr;

use serde_yaml::Value;
use tracing::{error, warn};
use uuid::Uuid;

use super::document::Document;
use super::loader::{as_bool, as_text};
use super::CONFIG_VERSION;

/// Geyser's default until August 2026, which named the HAProxy switch "use-proxy-protocol".
const OLD_HAPROXY_LIST_COMMENT: &str = "\
A list of allowed HAPROXY protocol speaking proxy IP addresses/subnets. Only effective when \"use-proxy-protocol\" is enabled, and
should really only be used when you are not able to use a proper firewall (usually true with shared hosting providers etc.).
Keeping this list empty means there is no IP address whitelist.
IP addresses, subnets, and links to plain text files are supported.";

const PROXIES: [&str; 3] = ["advanced", "bedrock", "haproxy-protocol-whitelisted-ips"];
const HAPROXY_SWITCH: [&str; 3] = ["advanced", "bedrock", "use-haproxy-protocol"];

/// The version of a file, -1 for one without.
pub(super) fn version(config: &Document) -> i64 {
    config.get(&["config-version"]).and_then(as_text).and_then(|version| version.parse().ok()).unwrap_or(-1)
}

/// Brings a file to [`CONFIG_VERSION`].
pub(super) fn apply(config: &mut Document) {
    from_geyserite(config);
    let version = version(config);
    if version < 5 {
        to_sections(config);
    }
    if version < 6 {
        let cooldown = config.get(&["gameplay", "show-cooldown"]).and_then(as_text);
        if cooldown.is_some_and(|cooldown| cooldown != "disabled") {
            config.set(&["gameplay", "show-cooldown"], "crosshair");
        }
    }
    if version < 7 {
        config.rename(&["gameplay", "show-cooldown"], &["gameplay", "cooldown-type"]);
    }
    if version < 11 {
        to_one_address_list(config);
    }
    if version < 12 {
        to_haproxy_list(config);
        // Old defaults offer "raknet", which no longer loads, on a line of its own, so the current
        // comment is written instead. A comment of the user's own rarely starts a line with it.
        let transport = ["bedrock", "transport"];
        if config
            .comment(&transport)
            .is_some_and(|comment| comment.lines().any(|line| line.trim().starts_with("\"raknet\"")))
        {
            config.remove_comment(&transport);
        }
    }
    if version < i64::from(CONFIG_VERSION) {
        config.set(&["config-version"], CONFIG_VERSION);
    }
}

/// Geyserite used to name some options differently from Geyser, whatever version its files had.
fn from_geyserite(config: &mut Document) {
    // Address and port were one option
    let address = config.get(&["bedrock", "address"]).and_then(as_text);
    if let Some(address) = address.and_then(|address| address.parse::<SocketAddr>().ok()) {
        config.set(&["bedrock", "address"], address.ip().to_string());
        if config.get(&["bedrock", "port"]).is_none() {
            config.set(&["bedrock", "port"], address.port());
        }
    }
    config.rename(&["bedrock", "enable_proxy_protocol"], &HAPROXY_SWITCH);
    config.rename(&["bedrock", "proxy_protocol_whitelist"], &PROXIES);
    if version(config) >= 5 && config.get(&["java"]).is_none() {
        config.rename(&["remote"], &["java"]);
        // Older files of Geyser have these as well, and move them below. They were what Geyserite
        // showed, even though there was a "motd" section.
        config.rename(&["bedrock", "motd1"], &["motd", "primary-motd"]);
        config.rename(&["bedrock", "motd2"], &["motd", "secondary-motd"]);
    }
}

/// To version 5, which sorts the options into sections.
fn to_sections(config: &mut Document) {
    // Java section
    if config.get(&["remote", "address"]).and_then(as_text).as_deref() == Some("auto") {
        // Auto-convert back to localhost
        config.set(&["remote", "address"], "127.0.0.1");
    }
    config.rename(&["remote", "use-proxy-protocol"], &["advanced", "java", "use-haproxy-protocol"]);
    config.rename(&["remote"], &["java"]);

    config.rename(&["bedrock", "motd1"], &["motd", "primary-motd"]);
    config.rename(&["bedrock", "motd2"], &["motd", "secondary-motd"]);
    for name in ["passthrough-motd", "passthrough-player-counts", "ping-passthrough-interval", "max-players"] {
        config.rename(&[name], &["motd", name]);
    }
    config.remove(&["legacy-ping-passthrough"]);

    match config.get(&["show-cooldown"]).and_then(as_text).as_deref() {
        Some("true") => config.set(&["show-cooldown"], "title"),
        Some("false") => config.set(&["show-cooldown"], "disabled"),
        _ => {}
    }
    if config.get(&["max-visible-custom-skulls"]).is_some()
        && config.get(&["allow-custom-skulls"]).is_some_and(|allowed| as_bool(allowed) != Some(true))
    {
        config.set(&["max-visible-custom-skulls"], 0);
    }
    config.rename(&["bedrock", "server-name"], &["gameplay", "server-name"]);
    for name in [
        "command-suggestions",
        "forward-player-ping",
        "show-cooldown",
        "show-coordinates",
        "disable-bedrock-scaffolding",
        "custom-skull-render-distance",
        "force-resource-packs",
        "xbox-achievements-enabled",
        "unusable-space-block",
        "max-visible-custom-skulls",
    ] {
        config.rename(&[name], &["gameplay", name]);
    }
    config.rename(&["add-non-bedrock-items"], &["gameplay", "enable-custom-content"]);
    config.rename(&["above-bedrock-nether-building"], &["gameplay", "nether-roof-workaround"]);
    if let Some(workaround) = config.remove(&["emote-offhand-workaround"]) {
        let workaround = as_text(&workaround);
        if workaround.as_deref() != Some("disabled") {
            warn!("The emote-offhand-workaround option has been removed from Geyser. If you still wish to have this functionality, use this Geyser extension: https://github.com/GeyserMC/EmoteOffhandExtension/");
        }
        if workaround.as_deref() == Some("no-emotes") {
            config.set(&["gameplay", "emotes-enabled"], false);
        }
    }
    for name in ["allow-third-party-capes", "allow-third-party-ears"] {
        if config.get(&[name]).is_some() {
            warn!("Third-party ears/capes have been removed from Geyser. If you still wish to have this functionality, use this Geyser extension: https://github.com/GeyserMC/ThirdPartyCosmetics");
        }
    }

    for name in ["cache-images", "scoreboard-packet-threshold", "add-team-suggestions", "floodgate-key-file"] {
        config.rename(&[name], &["advanced", name]);
    }
    let key_file = ["advanced", "floodgate-key-file"];
    if config.get(&key_file).and_then(as_text).as_deref() == Some("public-key.pem") {
        // Eliminate any legacy config values
        config.set(&key_file, "key.pem");
    }

    config.rename(&["bedrock", "broadcast-port"], &["advanced", "bedrock", "broadcast-port"]);
    config.rename(&["bedrock", "compression-level"], &["advanced", "bedrock", "compression-level"]);
    config.rename(&["bedrock", "enable-proxy-protocol"], &HAPROXY_SWITCH);
    config.rename(&["bedrock", "proxy-protocol-whitelisted-ips"], &PROXIES);
    config.rename(&["mtu"], &["advanced", "bedrock", "mtu"]);

    if config.get(&["metrics", "uuid"]).and_then(as_text).as_deref() == Some("generateduuid") {
        // Manually copied config without Metrics UUID creation?
        config.set(&["metrics", "uuid"], Uuid::new_v4().to_string());
    }
    config.rename(&["metrics", "uuid"], &["metrics-uuid"]);
    config.rename(&["metrics", "enabled"], &["enable-metrics"]);
}

/// To version 11, with one advertise-addresses list and stun-discovery switch for built-in and
/// external signaling.
fn to_one_address_list(config: &mut Document) {
    let mut addresses: Vec<String> = Vec::new();
    for mode in ["builtin", "nxs"] {
        if let Some(listed) = config.remove(&["bedrock", "signaling", mode, "advertise-addresses"]) {
            for address in texts(&listed) {
                let address = address.trim().to_owned();
                if !address.is_empty() && !addresses.contains(&address) {
                    addresses.push(address);
                }
            }
        }
    }
    if !addresses.is_empty() {
        config.set(&["bedrock", "signaling", "advertise-addresses"], addresses);
    }
    config.rename(&["advanced", "nxs", "stun-discovery"], &["bedrock", "signaling", "stun-discovery"]);
}

/// To version 12: listing HAProxy proxies turns the protocol on, so its switch is gone.
fn to_haproxy_list(config: &mut Document) {
    let listed = |config: &Document, path: &[&str]| config.get(path).is_some_and(|list| !texts(list).is_empty());
    let switch = config.get(&HAPROXY_SWITCH).map(|switch| as_bool(switch) == Some(true));
    let has_proxies = listed(config, &PROXIES);

    // Built-in signaling's proxies used to always give the player's address due to a bug, so
    // configs with one keep that
    let prefer = ["advanced", "bedrock", "prefer-signaling-proxy-address"];
    if config.get(&prefer).is_none()
        && (switch == Some(true) && has_proxies
            || listed(config, &["advanced", "bedrock", "signaling-trusted-proxies"]))
    {
        config.set(&prefer, true);
    }

    let Some(on) = switch else { return };
    // A comment naming the removed switch is stale, so the current one is written instead. The old
    // default named it wrong, so only that exact text goes, not a comment of the user's own.
    if config
        .comment(&PROXIES)
        .is_some_and(|comment| comment.contains("use-haproxy-protocol") || comment.trim() == OLD_HAPROXY_LIST_COMMENT)
    {
        config.remove_comment(&PROXIES);
    }
    if !on {
        // Ignored while it was off, and would turn it on now. Emptied rather than removed, so a
        // comment of the user's own stays.
        if config.get(&PROXIES).is_some() {
            config.set(&PROXIES, Value::Sequence(Vec::new()));
        }
    } else if !has_proxies {
        warn!(
            "\"use-haproxy-protocol\" has been removed: listing proxies in \"haproxy-protocol-whitelisted-ips\" under \
             \"advanced.bedrock\" now turns HAProxy protocol on. Yours was on with an empty list, which took a HAProxy \
             header from any address, so it is off until you list your proxies there."
        );
    }
    config.remove(&HAPROXY_SWITCH);
}

/// The texts in a list, or the one text that stands for it.
fn texts(list: &Value) -> Vec<String> {
    match list {
        Value::Sequence(items) => items.iter().filter_map(as_text).collect(),
        value => as_text(value).into_iter().collect(),
    }
}

/// Moves a "raknet" transport, which was removed, to "nethernet". Runs on the file at any version,
/// and again once overrides apply.
pub(super) fn move_raknet_only(config: &mut Document) {
    let transport = ["bedrock", "transport"];
    if !config.get(&transport).and_then(as_text).is_some_and(|name| name.eq_ignore_ascii_case("raknet")) {
        return;
    }
    error!("      / \\");
    error!("     /   \\      WARNING! Raknet-only transport has now been REMOVED.");
    error!("    /  |  \\     Your server now tries to use NetherNet transport,");
    error!("   /   |   \\    which means you MUST setup the network configurations required.");
    error!("  /         \\   Please see Geyser's blog post over at https://geysermc.org/blog/preparing-for-nethernet");
    error!(" /     o     \\  on how to configure NetherNet for your server.");
    error!("/_____________\\");
    // Not "both", so signaling and WebRTC can share the Bedrock port without RakNet in the way
    config.set(&transport, "nethernet");
}
