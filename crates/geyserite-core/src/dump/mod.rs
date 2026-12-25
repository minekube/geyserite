//! Everything about this server that helps to find a problem, without what is nobody else's business.
//!
//! Ported from: org/geysermc/geyser/dump/DumpInfo.java
//! Ported from: org/geysermc/geyser/dump/BootstrapDumpInfo.java
//! Ported from: org/geysermc/geyser/platform/standalone/GeyserStandaloneDumpInfo.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/dump/DumpInfo.java
//!
//! The names are the ones of Java, for the website that shows dumps. What only a JVM has is left out.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::net::{SocketAddr, UdpSocket};

use chrono::{Local, SecondsFormat};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

use crate::config::GeyserConfig;
use crate::constants::NAME;
use crate::geyser::Geyser;
use crate::network::protocol::{java_versions, DEFAULT_BEDROCK_PROTOCOL, SUPPORTED_PROTOCOLS};
use crate::network::Published;
use crate::registry::BlockRegistries;
use crate::registry::Registries;
use crate::text::asterisk::{censor_endpoint, censor_ip};
use crate::text::GeyserLocale;
use crate::util::{build_data, system, try_get_processor_name, WebUtils};

const HIDDEN: &str = "***";
const LOG_HOST: &str = "https://api.mclo.gs/1/log";

/// Collects a dump. With `full`, it has addresses too. `add_log` uploads the log and links to it.
pub async fn collect(geyser: &Geyser, full: bool, add_log: bool) -> Value {
    let config = geyser.config();
    let commit = build_data::COMMIT;
    let logs = if add_log { Some(upload_log(geyser).await) } else { None };

    let mut platforms: BTreeMap<String, usize> = BTreeMap::new();
    for session in geyser.session_manager().all_sessions() {
        *platforms.entry(format!("{:?}", session.device_os()).to_uppercase()).or_default() += 1;
    }
    let packs: Vec<Value> = Registries::resource_packs()
        .get()
        .values()
        .map(|holder| {
            let codec = holder.codec();
            json!({
                "name": holder.pack().manifest().header.name,
                "type": if codec.is_url_codec() { "GeyserUrlPackCodec" } else { "GeyserPathPackCodec" },
                "size": format!("{:.2} MB", codec.size() as f64 / 1_000_000.0),
            })
        })
        .collect();
    let extensions: Vec<Value> = geyser
        .extension_manager()
        .extensions()
        .iter()
        .map(|extension| extension.description())
        .map(|extension| {
            json!({
                "enabled": true,
                "name": extension.name(),
                "version": extension.version(),
                "apiVersion": extension.api_version(),
                "main": extension.main(),
                "authors": extension.authors(),
            })
        })
        .collect();

    let mut dump = json!({
        "versionInfo": {
            "name": NAME,
            "version": build_data::VERSION,
            "architecture": std::env::consts::ARCH,
            "operatingSystem": system::name(),
            "operatingSystemVersion": system::version(),
            "network": {
                "dockerCheck": in_docker(),
                "internalIP": if full { internal_ip() } else { Some(HIDDEN.to_owned()) },
            },
            "mcInfo": {
                "bedrockVersions": SUPPORTED_PROTOCOLS.iter().flat_map(|protocol| protocol.minecraft_versions).collect::<Vec<_>>(),
                "bedrockProtocols": SUPPORTED_PROTOCOLS.iter().map(|protocol| protocol.protocol).collect::<Vec<_>>(),
                "defaultBedrockProtocol": DEFAULT_BEDROCK_PROTOCOL,
                "javaVersions": java_versions(),
                "javaProtocol": geyserite_protocol_java::minecraft_codec::PROTOCOL_VERSION,
            },
        },
        "cpuCount": std::thread::available_parallelism().map_or(1, usize::from),
        "cpuName": try_get_processor_name(),
        "systemLocale": GeyserLocale::get_default_locale(),
        "systemEncoding": "UTF-8",
        "systemTime": Local::now().to_rfc3339_opts(SecondsFormat::Secs, true),
        "systemTimeZone": Local::now().offset().to_string(),
        "gitInfo": {
            "buildNumber": build_data::BUILD_NUMBER,
            "git.commit.id.abbrev": commit.get(..7).unwrap_or(commit),
            "git.commit.id": commit,
            "git.branch": build_data::BRANCH,
        },
        "config": censored_config(&config, full),
        "userPlatforms": platforms,
        "connectionAttempts": geyser.connection_attempts(),
        "hash": own_hash().unwrap_or_else(|_| "unknown".to_owned()),
        "ramInfo": { "resident": system::resident_memory().map(|bytes| bytes / (1024 * 1024)) },
        "bootstrapInfo": { "platform": { "platformName": "Standalone" }, "isGui": false },
        "flagsInfo": { "flags": [] },
        "extensionInfo": extensions,
        "packInfo": packs,
        "mappingInfo": {
            "customSkulls": BlockRegistries::custom_skulls().len(),
            "customItems": geyser.custom_item_registry().registered().len(),
            "customEntities": geyser.entity_definitions().custom_definitions().len(),
        },
        "netherNetInfo": geyser.nethernet().map(|nethernet| {
            let mut info = Map::new();
            if let Some(builtin) = &nethernet.builtin {
                let builtin = builtin_info(&builtin.advertised, builtin.stun, &builtin.discovered(), full);
                info.insert("builtin".to_owned(), builtin);
            }
            if let Some(published) = nethernet.external.published() {
                info.insert("nxs".to_owned(), nxs_info(&published, full));
            }
            info
        }),
    });
    if let Some(link) = logs {
        dump["logsInfo"] = json!({ "link": link });
    }
    dump
}

/// What built-in signaling sends to joining players.
///
/// Ported from: `DumpInfo.NetherNetInfo.Builtin`
fn builtin_info(advertised: &[SocketAddr], stun: bool, discovered: &[SocketAddr], full: bool) -> Value {
    json!({
        "advertised": shown(advertised, full),
        "stunDiscovery": stun,
        "discovered": shown(discovered, full),
    })
}

/// What the external signaling service sends to joining players. The id is not secret.
///
/// Ported from: `DumpInfo.NetherNetInfo.Nxs`
fn nxs_info(published: &Published, full: bool) -> Value {
    let (addresses, families) = match &published.endpoints {
        Some(confirmed) => (&*confirmed.endpoints, &*confirmed.assisted_families),
        None => (&[][..], &[][..]),
    };
    let mut families: Vec<u8> = families.iter().map(|family| family.number()).collect();
    families.sort_unstable();
    let mut info = json!({
        "confirmed": published.endpoints.is_some(),
        "clockOffsetMillis": published.clock_offset_millis,
        "addresses": shown(addresses, full),
        "assistedFamilies": families,
    });
    if let Some(id) = &published.instance_id {
        info["instanceId"] = id.as_str().into();
    }
    info
}

/// Public addresses are only shown in a full dump.
fn shown(addresses: &[SocketAddr], full: bool) -> Vec<String> {
    let shown = |address: &SocketAddr| if full { address.to_string() } else { censor_endpoint(*address) };
    addresses.iter().map(shown).collect()
}

/// The config as it is used. Passwords and tokens are never in it.
///
/// Ported from: the `@Asterisk` and `@Secret` fields of `GeyserConfig`
fn censored_config(config: &GeyserConfig, full: bool) -> Value {
    let mut config = serde_json::to_value(config).expect("the config has nothing but text and numbers");
    for secret in ["/bedrock/signaling/builtin/https/password", "/bedrock/signaling/nxs/token"] {
        let value = config.pointer_mut(secret).expect("a secret has moved in the config");
        if value.as_str() != Some("") {
            *value = HIDDEN.into();
        }
    }
    if !full {
        for address in [
            "/bedrock/address",
            "/bedrock/signaling/advertise-addresses",
            "/java/address",
            "/advanced/bedrock/haproxy-protocol-whitelisted-ips",
            "/advanced/bedrock/signaling-trusted-proxies",
            "/advanced/bedrock/webrtc-proxy-protocol-relays",
        ] {
            censor(config.pointer_mut(address).expect("an address has moved in the config"));
        }
    }
    config
}

fn censor(value: &mut Value) {
    match value {
        Value::String(address) => *address = censor_ip(address).to_owned(),
        Value::Array(addresses) => addresses.iter_mut().for_each(censor),
        _ => {}
    }
}

async fn upload_log(geyser: &Geyser) -> Option<String> {
    let log = fs::read_to_string(geyser.bootstrap().log_file()?).ok()?;
    let answer = WebUtils::post_form(LOG_HOST, &[("content", &log)]).await.ok()?;
    serde_json::from_str::<Value>(&answer).ok()?["url"].as_str().map(str::to_owned)
}

/// SHA-256 of the running program.
fn own_hash() -> io::Result<String> {
    let mut hash = Sha256::new();
    io::copy(&mut fs::File::open(std::env::current_exe()?)?, &mut hash)?;
    Ok(hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}

/// The address this machine has on the way to the internet. Nothing is sent for it.
fn internal_ip() -> Option<String> {
    let socket = UdpSocket::bind(("0.0.0.0", 0)).ok()?;
    socket.connect(("geysermc.org", 80)).ok()?;
    Some(socket.local_addr().ok()?.ip().to_string())
}

fn in_docker() -> bool {
    fs::read_to_string("/proc/1/cgroup").is_ok_and(|groups| groups.contains("docker"))
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::network::external_signaling::{Family, PublishedEndpoints};

    use super::*;

    /// What the service sends: a public IPv4, a public IPv6 and a LAN address.
    fn published() -> Published {
        let endpoints = ["198.51.100.1:19132", "[2001:db8::1]:19133", "192.168.1.5:19132"];
        Published {
            endpoints: Some(PublishedEndpoints {
                endpoints: endpoints.iter().map(|endpoint| endpoint.parse().unwrap()).collect(),
                assisted_families: vec![Family::V6, Family::V4],
            }),
            instance_id: Some("srv_01HZX".to_owned()),
            clock_offset_millis: -125_000,
        }
    }

    /// Ported from: org/geysermc/geyser/dump/DumpSecretsTest.java
    #[test]
    fn hides_where_players_are_sent_unless_the_dump_is_full() {
        let found = ["198.51.100.1:19132".parse().unwrap()];
        assert_eq!(
            builtin_info(&[], true, &found, false),
            json!({ "advertised": [], "stunDiscovery": true, "discovered": ["***:19132"] })
        );
        assert_eq!(builtin_info(&[], true, &found, true)["discovered"], json!(["198.51.100.1:19132"]));

        assert_eq!(
            nxs_info(&published(), false),
            json!({
                "confirmed": true,
                "instanceId": "srv_01HZX",
                "clockOffsetMillis": -125_000,
                "addresses": ["***:19132", "[***]:19133", "192.168.1.5:19132"],
                "assistedFamilies": [4, 6],
            })
        );
        assert_eq!(
            nxs_info(&published(), true)["addresses"],
            json!(["198.51.100.1:19132", "[2001:db8::1]:19133", "192.168.1.5:19132"])
        );
    }

    /// Ported from: org/geysermc/geyser/dump/DumpSecretsTest.java
    #[test]
    fn a_service_that_confirmed_nothing_is_still_in_the_dump() {
        let unknown = Published { endpoints: None, instance_id: None, clock_offset_millis: 0 };
        assert_eq!(
            nxs_info(&unknown, false),
            json!({ "confirmed": false, "clockOffsetMillis": 0, "addresses": [], "assistedFamilies": [] })
        );
    }

    fn config() -> GeyserConfig {
        let mut config = GeyserConfig::default();
        config.remote.address = "198.51.100.7".to_owned();
        config.bedrock.signaling.advertise_addresses = vec!["203.0.113.9".to_owned(), "play.example.com".to_owned()];
        config.bedrock.signaling.builtin.https.password = "hunter2".to_owned();
        config.bedrock.signaling.nxs.token = "token-1".to_owned();
        config.advanced.bedrock.haproxy_protocol_whitelisted_ips = vec!["192.0.2.1".to_owned()];
        config
    }

    #[test]
    fn hides_addresses_and_secrets() {
        let dump = censored_config(&config(), false);
        assert_eq!(dump["java"]["address"], "***");
        assert_eq!(dump["bedrock"]["address"], "0.0.0.0");
        assert_eq!(dump["bedrock"]["signaling"]["advertise-addresses"], json!(["***", "***"]));
        let text = dump.to_string();
        for hidden in ["198.51.100.7", "203.0.113.9", "play.example.com", "192.0.2.1", "hunter2", "token-1"] {
            assert!(!text.contains(hidden), "{hidden} is in the dump");
        }
    }

    #[test]
    fn a_full_dump_still_has_no_secrets() {
        let dump = censored_config(&config(), true);
        assert_eq!(dump["java"]["address"], "198.51.100.7");
        let text = dump.to_string();
        assert!(!text.contains("hunter2") && !text.contains("token-1"));
        assert_eq!(censored_config(&GeyserConfig::default(), true)["bedrock"]["signaling"]["nxs"]["token"], "");
    }
}
