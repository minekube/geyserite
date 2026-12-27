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
use geyserite_api::PlatformType;
use serde_json::{json, Map, Value};
use sha2::Sha256;

use crate::config::{GeyserConfig, SECRETS};
use crate::constants::NAME;
use crate::geyser::Geyser;
use crate::network::protocol::{java_versions, DEFAULT_BEDROCK_PROTOCOL, SUPPORTED_PROTOCOLS};
use crate::network::Published;
use crate::registry::BlockRegistries;
use crate::registry::Registries;
use crate::text::asterisk::{censor_endpoint, censor_ip};
use crate::text::GeyserLocale;
use crate::util::file_utils::hash_of_file;
use crate::util::{build_data, system, try_get_processor_name, WebUtils};

const HIDDEN: &str = "***";
const LOG_HOST: &str = "https://api.mclo.gs/1/log";

/// Collects a dump. With `full`, it has addresses too. `add_log` uploads the log and links to it.
pub async fn collect(geyser: &Geyser, full: bool, add_log: bool) -> Value {
    let config = geyser.config();
    let commit = build_data::commit();
    let logs = if add_log { Some(upload_log(geyser).await) } else { None };

    let mut platforms: BTreeMap<&str, usize> = BTreeMap::new();
    for session in geyser.session_manager().all_sessions() {
        *platforms.entry(session.device_os().display_name()).or_default() += 1;
    }
    let packs: Vec<Value> = Registries::resource_packs()
        .get()
        .iter()
        .rev()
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
        "systemTimeZone": iana_time_zone::get_timezone().unwrap_or_else(|_| Local::now().offset().to_string()),
        // Without Java's `git.remote.origin.url` (DumpInfo.java:119 and 392). This differs on purpose: dumps
        // are uploaded to a public website, and the address of our repository is private.
        "gitInfo": {
            "buildNumber": build_data::build_number().to_string(),
            "git.commit.id.abbrev": commit.get(..7).unwrap_or(commit),
            "git.commit.id": commit,
            "git.branch": build_data::branch(),
        },
        "config": censored_config(&config, full),
        "userPlatforms": platforms,
        "connectionAttempts": geyser.connection_attempts(),
        "hash": own_hash().unwrap_or_else(|_| "unknown".to_owned()),
        "ramInfo": { "resident": system::resident_memory().map(|bytes| bytes / (1024 * 1024)) },
        "bootstrapInfo": { "platform": { "platformName": PlatformType::Standalone.platform_name() }, "isGui": false },
        "flagsInfo": { "flags": [] },
        "extensionInfo": extensions,
        "packInfo": packs,
        "mappingInfo": {
            "customBlocks": BlockRegistries::get_default_mappings().map_or(0, |blocks| blocks.custom_block_count()),
            "customSkulls": BlockRegistries::custom_skulls().len(),
            "customItems": geyser.custom_item_registry().count(),
            "customEntities": geyser.entity_definitions().custom_definitions().len(),
        },
        "netherNetInfo": geyser.nethernet().map(|nethernet| {
            let mut info = Map::new();
            if let Some(builtin) = &nethernet.builtin {
                let builtin = builtin_signaling(&builtin.advertised, builtin.stun, &builtin.discovered(), full);
                info.insert("builtin".to_owned(), builtin);
            }
            if let Some(published) = nethernet.external.published() {
                info.insert("nxs".to_owned(), external_signaling(&published, full));
            }
            info
        }).unwrap_or_default(),
    });
    if let Some(link) = logs {
        dump["logsInfo"] = json!({ "link": link });
    }
    dump
}

/// What built-in signaling sends to joining players.
///
/// Ported from: `DumpInfo.NetherNetInfo.Builtin`
fn builtin_signaling(advertised: &[SocketAddr], stun: bool, discovered: &[SocketAddr], full: bool) -> Value {
    json!({
        "advertised": shown(advertised, full),
        "stunDiscovery": stun,
        "discovered": shown(discovered, full),
    })
}

/// What the external signaling service sends to joining players. The id is not secret.
///
/// Ported from: `DumpInfo.NetherNetInfo.Nxs`
fn external_signaling(published: &Published, full: bool) -> Value {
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
    for secret in SECRETS {
        let secret = format!("/{}", secret.replace('.', "/"));
        let value = config.pointer_mut(&secret).expect("a secret has moved in the config");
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
    let hash = hash_of_file::<Sha256>(std::env::current_exe()?)?;
    Ok(hash.iter().map(|byte| format!("{byte:02x}")).collect())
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

/// Ported from: org/geysermc/geyser/dump/DumpSecretsTest.java
#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::network::external_signaling::{Family, PublishedEndpoints};

    use super::*;

    const ADDRESSES: [&str; 5] = ["198.51.100.1", "192.168.1.5", "::", "198.51.100.2:19133", "test.geysermc.org"];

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

    #[test]
    fn hides_where_the_service_sends_players_unless_the_dump_is_full() {
        assert_eq!(
            external_signaling(&published(), false),
            json!({
                "confirmed": true,
                "instanceId": "srv_01HZX",
                "clockOffsetMillis": -125_000,
                "addresses": ["***:19132", "[***]:19133", "192.168.1.5:19132"],
                "assistedFamilies": [4, 6],
            })
        );
        assert_eq!(
            external_signaling(&published(), true)["addresses"],
            json!(["198.51.100.1:19132", "[2001:db8::1]:19133", "192.168.1.5:19132"])
        );
    }

    #[test]
    fn a_service_that_confirmed_nothing_is_still_in_the_dump() {
        let unknown = Published { endpoints: None, instance_id: None, clock_offset_millis: 0 };
        assert_eq!(
            external_signaling(&unknown, false),
            json!({ "confirmed": false, "clockOffsetMillis": 0, "addresses": [], "assistedFamilies": [] })
        );
    }

    fn config() -> GeyserConfig {
        let mut config = GeyserConfig::default();
        config.remote.address = "198.51.100.7".to_owned();
        let signaling = &mut config.bedrock.signaling;
        signaling.advertise_addresses = ADDRESSES.map(str::to_owned).to_vec();
        signaling.builtin.https.certificate = "cert.pem".to_owned();
        signaling.builtin.https.private_key = "key.pem".to_owned();
        signaling.builtin.https.password = "keystore-secret".to_owned();
        signaling.nxs.token = "yaml-secret".to_owned();
        config.advanced.bedrock.haproxy_protocol_whitelisted_ips = vec!["192.0.2.1".to_owned()];
        config
    }

    #[test]
    fn no_dump_has_secrets() {
        for full in [false, true] {
            let dump = censored_config(&config(), full);
            let signaling = &dump["bedrock"]["signaling"];
            assert_eq!(signaling["nxs"]["token"], "***");
            assert_eq!(signaling["builtin"]["https"]["password"], "***");
            let text = dump.to_string();
            assert!(!text.contains("yaml-secret") && !text.contains("keystore-secret"));

            // Paths are not secret and are worth having for support, as is that there is no secret
            assert_eq!(signaling["builtin"]["https"]["certificate"], "cert.pem");
            assert_eq!(signaling["builtin"]["https"]["private-key"], "key.pem");
            let without = censored_config(&GeyserConfig::default(), full);
            assert_eq!(without["bedrock"]["signaling"]["nxs"]["token"], "");
        }
    }

    #[test]
    fn only_a_full_dump_has_public_addresses() {
        let dump = censored_config(&config(), false);
        assert_eq!(dump["java"]["address"], "***");
        assert_eq!(dump["bedrock"]["address"], "0.0.0.0");
        // Local and wildcard entries stay readable
        assert_eq!(
            dump["bedrock"]["signaling"]["advertise-addresses"],
            json!(["***", "192.168.1.5", "::", "***", "***"])
        );
        assert_eq!(dump["advanced"]["bedrock"]["haproxy-protocol-whitelisted-ips"], json!(["***"]));

        let dump = censored_config(&config(), true);
        assert_eq!(dump["java"]["address"], "198.51.100.7");
        assert_eq!(dump["bedrock"]["signaling"]["advertise-addresses"], json!(ADDRESSES));
    }

    #[test]
    fn addresses_of_signaling_keep_their_ports() {
        let addresses =
            ["198.51.100.1:19132", "[2001:db8::1]:19133", "192.168.1.5:19132"].map(|address| address.parse().unwrap());
        assert_eq!(
            builtin_signaling(&addresses, false, &[], false),
            json!({ "advertised": ["***:19132", "[***]:19133", "192.168.1.5:19132"], "stunDiscovery": false, "discovered": [] })
        );
        assert_eq!(
            builtin_signaling(&[], true, &addresses[..1], true),
            json!({ "advertised": [], "stunDiscovery": true, "discovered": ["198.51.100.1:19132"] })
        );
    }

    /// The whole dump, as the command writes it
    #[tokio::test]
    async fn has_what_support_asks_for() {
        let geyser = Geyser::init(GeyserConfig::default(), None);
        let dump = collect(geyser, false, false).await;
        assert_eq!(dump["bootstrapInfo"]["platform"]["platformName"], "Standalone");
        assert_eq!(dump["versionInfo"]["network"]["internalIP"], "***");
        assert!(dump["mappingInfo"]["customBlocks"].is_u64());
        let mut git: Vec<_> = dump["gitInfo"].as_object().unwrap().keys().collect();
        git.sort();
        assert_eq!(
            git,
            ["buildNumber", "git.branch", "git.commit.id", "git.commit.id.abbrev"],
            "nothing about where it is from"
        );
        assert_eq!(dump["netherNetInfo"], json!({}), "nothing listens in tests");
        assert!(chrono::DateTime::parse_from_rfc3339(dump["systemTime"].as_str().unwrap()).is_ok());
        assert!(!dump["systemTimeZone"].as_str().unwrap().is_empty());
        assert!(dump.get("logsInfo").is_none(), "nothing is uploaded without being asked to");
    }
}
