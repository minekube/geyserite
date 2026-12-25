//! The NetherNet (WebRTC) side of the Bedrock server, with built-in signaling.
//!
//! Ported from: org/geysermc/geyser/network/bedrock/nethernet/NetherNetServer.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/bedrock/nethernet/NetherNetServer.java
//!
//! Signaling listens on the Bedrock port over TCP, WebRTC on "webrtc-port" over UDP, or on the
//! Bedrock port if that is 0. The signing identity lives in the "nethernet" folder next to the
//! config. The external signaling service is not ported, and a config that asks for it is refused.
//!
//! What Java reads from system properties comes from environment variables here, such as
//! `GEYSER_STUN_SERVERS` for `geyserStunServers`.

use std::future::Future;
use std::net::SocketAddr;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;

use anyhow::{anyhow, bail, Context};
use bedrock_protocol_rs::network::nethernet::{
    AnyToken, Claims, Https, JoinFailure, NetherNetConfig, NetherNetListener, OperatorIdentity, ResponseHeaders,
    StunServers, TokenTrust,
};
use geyserite_api::SignalingMode;
use tracing::{debug, error, info, warn};

use super::server::SERVER_NAME;
use super::{bedrock_ping_handler, secret_value, trusted_proxies};
use crate::auth::{prefetch_full_token_keys, validate_full_token};
use crate::config::GeyserConfig;
use crate::geyser::Geyser;
use crate::privacy::PrivacyPolicy;

/// Two operators, as either may be blocked where a server runs.
const DEFAULT_STUN_SERVERS: [&str; 2] = ["stun:stun.cloudflare.com:3478", "stun:stun.l.google.com:19302"];
/// The TCP port of signaling, for hosts that route it on its own instead of on the Bedrock port.
const SIGNALING_PORT: &str = "GEYSER_SIGNALING_PORT";
/// Comma separated addresses to use instead of "advertise-addresses".
const ADVERTISE_ADDRESSES: &str = "GEYSER_ADVERTISE_ADDRESSES";
/// Comma separated STUN servers to use instead of the default ones. Empty asks none.
const STUN_SERVERS: &str = "GEYSER_STUN_SERVERS";
/// Comma separated "Name: value" headers to send with every signaling response. Only hosts set it.
const ADDITIONAL_HEADERS: &str = "GEYSER_ADDITIONAL_HEADERS";

/// How much of a name an unverified client claims ends up in the log.
const MAX_LOGGED_NAME: usize = 32;

/// Starts listening as the config says.
pub(super) async fn bind(
    config: Arc<GeyserConfig>,
    config_folder: &Path,
    privacy_policy: Arc<PrivacyPolicy>,
) -> anyhow::Result<NetherNetListener> {
    refuse_unsupported(&config)?;
    let bedrock = &config.bedrock;
    let advanced = &config.advanced.bedrock;
    let webrtc_port = webrtc_port(&config);
    if bedrock.transport.raknet() && webrtc_port == bedrock.address.port() {
        bail!(
            "NetherNet will not start! With the \"both\" transport, RakNet and NetherNet each need their own UDP \
             port, but both are set to {webrtc_port}. Set \"webrtc-port\" in the \"bedrock\" section to a different \
             available port."
        );
    }
    if bedrock.address.ip().is_loopback() {
        // ICE binds to this address too, and clients never offer loopback candidates
        warn!(
            "The Bedrock \"address\" {} is a loopback address which only accepts connections from this machine. \
             NetherNet cannot work that way: every player will time out, including ones on this machine. Set \
             \"address\" in the \"bedrock\" section to 0.0.0.0, or to this machine's local network address.",
            bedrock.address.ip()
        );
    }

    if advanced.prefer_signaling_proxy_address
        && advanced.haproxy_protocol_whitelisted_ips.is_empty()
        && advanced.signaling_trusted_proxies.is_empty()
    {
        warn!(
            "\"prefer-signaling-proxy-address\" does nothing, as neither \"haproxy-protocol-whitelisted-ips\" nor \
             \"signaling-trusted-proxies\" lists a proxy in front of built-in signaling."
        );
    }

    let property = |name: &str| std::env::var(name).ok();
    let will_not_start = "Built-in signaling will not start!";
    let Announced { advertised_addresses, stun_servers } = announced(&config, property).context(will_not_start)?;
    let response_headers = response_headers(property).context(will_not_start)?;
    let https = https(&config, config_folder).context("Built-in signaling could not start")?;
    let scheme = if https.is_some() { "https" } else { "http" };

    let identity_file = config_folder.join("nethernet").join("identity.pem");
    // Created on the first start and kept afterwards, as clients pin its public key
    let identity = OperatorIdentity::load_or_create(
        &identity_file,
        &format!("{SERVER_NAME}-{}", config.gameplay.server_name),
    )
    .with_context(|| {
        format!(
            "Built-in signaling will not start! Could not load or create this server's identity file, {}. Only delete \
             that file if it cannot be recovered: a new identity means every player has to confirm this server again",
            identity_file.display()
        )
    })?;

    let trust: Arc<dyn TokenTrust> = if advanced.validate_bedrock_login {
        Arc::new(MinecraftAuth)
    } else {
        // Behind a proxy the peer is the proxy, signing its own assertion
        Arc::new(AnyToken)
    };

    let status_config = config.clone();
    let listener = NetherNetListener::bind(NetherNetConfig {
        signaling_address: signaling_address(bedrock.address, property),
        webrtc_port,
        advertised_addresses,
        stun_servers,
        https,
        response_headers,
        forwarded_for_proxies: trusted_proxies::parse(&advanced.signaling_trusted_proxies).await,
        // The same proxies RakNet takes, here for the TCP side
        proxy_protocol_proxies: trusted_proxies::parse(&advanced.haproxy_protocol_whitelisted_ips).await,
        media_relays: trusted_proxies::parse(&advanced.webrtc_proxy_protocol_relays).await,
        prefer_proxied_address: advanced.prefer_signaling_proxy_address,
        identity,
        trust,
        status: Box::new(move |_| {
            let players = Geyser::try_instance().map_or(0, |geyser| geyser.session_manager().session_count());
            bedrock_ping_handler::on_query(&status_config, u32::try_from(players).unwrap_or(u32::MAX))
        }),
        log_addresses: Box::new({
            let privacy_policy = privacy_policy.clone();
            move || privacy_policy.allows_player_details()
        }),
        on_join_failed: Box::new(move |failure| {
            warn!("{}", failure.message(&who(&failure, &privacy_policy)));
            debug!("Join from {} failed: {}", privacy_policy.address(failure.client), failure.detail());
        }),
    })
    .await
    .context("Built-in signaling could not start")?;

    let signaling = listener.signaling_address();
    if listener.webrtc_port() == signaling.port() {
        info!("Built-in signaling started on {scheme}://{signaling}");
    } else {
        info!(
            "Built-in signaling started on {scheme}://{signaling}, with NetherNet on UDP port {}",
            listener.webrtc_port()
        );
    }
    Ok(listener)
}

/// The UDP port for WebRTC.
fn webrtc_port(config: &GeyserConfig) -> u16 {
    match config.bedrock.webrtc_port {
        0 => config.bedrock.address.port(),
        port => port,
    }
}

/// Where signaling listens: on the Bedrock port, unless the environment names one.
fn signaling_address(bedrock: SocketAddr, property: impl Fn(&str) -> Option<String>) -> SocketAddr {
    let Some(value) = property(SIGNALING_PORT).filter(|value| !value.is_empty()) else {
        return bedrock;
    };
    match value.parse() {
        Ok(port @ 1..) => SocketAddr::new(bedrock.ip(), port),
        _ => {
            error!("Invalid port in {SIGNALING_PORT}: {value}. It must be between 1 and 65535. Using the Bedrock port.");
            bedrock
        }
    }
}

/// Where clients are told to connect to.
struct Announced {
    advertised_addresses: Vec<String>,
    stun_servers: StunServers,
}

/// Reads what to announce. `property` looks up an environment variable.
fn announced(config: &GeyserConfig, property: impl Fn(&str) -> Option<String>) -> anyhow::Result<Announced> {
    let signaling = &config.bedrock.signaling;
    let mut advertised_addresses = entries(property(ADVERTISE_ADDRESSES).unwrap_or_default().split(','));
    if advertised_addresses.is_empty() {
        advertised_addresses = entries(signaling.advertise_addresses.iter().map(String::as_str));
    } else {
        info!("Advertised addresses set from {ADVERTISE_ADDRESSES}: {}", advertised_addresses.join(", "));
    }

    // Configured addresses already say what STUN would find, and behind relays it would find this host,
    // which players cannot reach
    let unused = if !signaling.stun_discovery {
        Some("\"stun-discovery\" is off")
    } else if !advertised_addresses.is_empty() {
        Some("\"advertise-addresses\" is set")
    } else if !config.advanced.bedrock.webrtc_proxy_protocol_relays.is_empty() {
        Some("\"webrtc-proxy-protocol-relays\" is set")
    } else {
        None
    };
    let stun_servers = match (unused, property(STUN_SERVERS)) {
        (None, None) => DEFAULT_STUN_SERVERS.map(str::to_owned).to_vec(),
        (None, Some(servers)) => {
            let servers = entries(servers.split(','));
            let shown = if servers.is_empty() { "none".to_owned() } else { servers.join(", ") };
            info!("STUN servers set from {STUN_SERVERS}: {shown}");
            servers
        }
        (Some(reason), given) => {
            if given.is_some() {
                warn!("{STUN_SERVERS} is ignored, as {reason}");
            }
            Vec::new()
        }
    };
    let stun_servers = StunServers::parse(&stun_servers)
        .map_err(|error| anyhow!("Invalid entry in {STUN_SERVERS}: {error}"))?;
    Ok(Announced { advertised_addresses, stun_servers })
}

/// Each entry once, without blank ones.
fn entries<'a>(listed: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut entries: Vec<String> = Vec::new();
    for entry in listed.map(str::trim).filter(|entry| !entry.is_empty()) {
        if !entries.iter().any(|known| known == entry) {
            entries.push(entry.to_owned());
        }
    }
    entries
}

fn response_headers(property: impl Fn(&str) -> Option<String>) -> anyhow::Result<ResponseHeaders> {
    let Some(entries) = property(ADDITIONAL_HEADERS) else {
        return Ok(ResponseHeaders::default());
    };
    let invalid = |error| anyhow!("Invalid entry in {ADDITIONAL_HEADERS}: {error}");
    let headers = additional_headers(&entries).map_err(invalid)?;
    let read = ResponseHeaders::new(&headers).map_err(invalid)?;
    if !headers.is_empty() {
        let names: Vec<&str> = headers.iter().map(|(name, _)| name.as_str()).collect();
        info!("Signaling response headers set from {ADDITIONAL_HEADERS}: {}", names.join(", "));
    }
    Ok(read)
}

/// Splits the headers at commas. A part that does not start with a header name and a colon carries on the
/// value before it, as in "Cache-Control: no-cache, no-store", and a name given twice joins its values.
fn additional_headers(entries: &str) -> Result<Vec<(String, String)>, String> {
    let is_name = |name: &str| {
        !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+.^_`|~-".contains(&byte))
    };
    let mut headers: Vec<(String, String)> = Vec::new();
    let mut current = None;
    for entry in entries.split(',').map(str::trim).filter(|entry| !entry.is_empty()) {
        let header = entry.split_once(':').map(|(name, value)| (name.trim(), value.trim()));
        let value = match header.filter(|(name, _)| is_name(name)) {
            Some((name, value)) => {
                let known = headers.iter().position(|(known, _)| known == name);
                current = Some(known.unwrap_or_else(|| {
                    headers.push((name.to_owned(), String::new()));
                    headers.len() - 1
                }));
                value
            }
            None => entry,
        };
        let index = current.ok_or_else(|| format!("\"{entry}\" is not \"Name: value\""))?;
        let joined = &mut headers[index].1;
        if !joined.is_empty() {
            joined.push_str(", ");
        }
        joined.push_str(value);
    }
    Ok(headers)
}

/// The certificate to serve signaling with, if there is one.
fn https(config: &GeyserConfig, folder: &Path) -> anyhow::Result<Option<Https>> {
    let https = &config.bedrock.signaling.builtin.https;
    if https.certificate.trim().is_empty() {
        return Ok(None);
    }
    let certificate = folder.join(&https.certificate);
    let password = secret_value::resolve(&https.password, folder)?;
    let read = if https.private_key.trim().is_empty() {
        Https::from_keystore(&certificate, &password)
    } else {
        let password = Some(password.as_str()).filter(|password| !password.trim().is_empty());
        Https::from_pem(&certificate, &folder.join(&https.private_key), password)
    };
    read.map(Some).map_err(anyhow::Error::msg)
}

/// Fails on settings that would be ignored otherwise, naming what to change.
fn refuse_unsupported(config: &GeyserConfig) -> anyhow::Result<()> {
    if config.bedrock.signaling.mode != SignalingMode::Builtin {
        bail!(
            "\"bedrock.signaling.mode\" asks for the external signaling service, which Geyserite does not support yet. \
             Set it to \"builtin\"."
        );
    }
    for (setting, used) in [
        ("bedrock.enable_proxy_protocol", config.bedrock.enable_proxy_protocol),
        ("advanced.bedrock.use-haproxy-protocol", config.advanced.bedrock.use_haproxy_protocol),
    ] {
        if used {
            bail!(
                "\"{setting}\" no longer exists. List your proxies in \"haproxy-protocol-whitelisted-ips\" in the \
                 \"advanced.bedrock\" section instead, which turns the PROXY protocol on for them."
            );
        }
    }
    Ok(())
}

/// What to call a player whose join failed. The name comes from a token that may be made up.
fn who(failure: &JoinFailure, privacy_policy: &PrivacyPolicy) -> String {
    let claimed = failure.player.as_deref().filter(|_| privacy_policy.allows_player_details()).unwrap_or_default();
    let printable: String = claimed.chars().filter(|letter| !letter.is_control()).collect();
    match printable.trim() {
        "" => "A player".to_owned(),
        name => name.chars().take(MAX_LOGGED_NAME).collect(),
    }
}

/// Trusts tokens Minecraft's authorization service signed.
struct MinecraftAuth;

impl TokenTrust for MinecraftAuth {
    fn prepare(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async {
            if let Err(error) = prefetch_full_token_keys().await {
                debug!("Could not fetch the keys of Minecraft's authorization service ahead of time: {error}");
            }
        })
    }

    fn claims<'a>(
        &'a self,
        token: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<Claims, String>> + Send + 'a>> {
        Box::pin(async move {
            validate_full_token(token).await.map_err(|error| error.to_string())?;
            AnyToken.claims(token).await
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(yaml: &str) -> GeyserConfig {
        serde_yaml::from_str(yaml).unwrap()
    }

    #[test]
    fn refuses_what_it_would_ignore() {
        for (yaml, setting) in [
            ("bedrock: { signaling: { mode: nxs } }", "bedrock.signaling.mode"),
            ("bedrock: { signaling: { mode: hybrid } }", "bedrock.signaling.mode"),
            ("bedrock: { enable_proxy_protocol: true }", "bedrock.enable_proxy_protocol"),
            ("advanced: { bedrock: { use-haproxy-protocol: true } }", "advanced.bedrock.use-haproxy-protocol"),
        ] {
            let refusal = refuse_unsupported(&config(yaml)).unwrap_err().to_string();
            assert!(refusal.starts_with(&format!("\"{setting}\"")), "{refusal}");
        }
        refuse_unsupported(&GeyserConfig::default()).unwrap();
    }

    #[test]
    fn signaling_can_have_a_port_of_its_own() {
        let bedrock: SocketAddr = "192.0.2.1:19132".parse().unwrap();
        for (given, port) in [(None, 19132), (Some(""), 19132), (Some("8080"), 8080), (Some("0"), 19132), (Some("65536"), 19132)] {
            let address = signaling_address(bedrock, |_| given.map(str::to_owned));
            assert_eq!(address, SocketAddr::new(bedrock.ip(), port), "{given:?}");
        }
    }

    #[test]
    fn announces_what_is_configured_or_else_what_stun_finds() {
        let read = |yaml: &str, given: &[(&str, &str)]| {
            let property = |name: &str| given.iter().find(|(known, _)| *known == name).map(|(_, value)| value.to_string());
            announced(&config(yaml), property)
                .map(|announced| (announced.advertised_addresses, !announced.stun_servers.is_empty()))
                .map_err(|error| error.to_string())
        };
        let addresses = |listed: &[&str]| listed.iter().map(|address| address.to_string()).collect::<Vec<_>>();
        let listed = "bedrock: { signaling: { advertise-addresses: [' 198.51.100.1 ', '', 198.51.100.1, a.example] } }";
        let stun = |servers| (STUN_SERVERS, servers);

        assert_eq!(read("{}", &[]).unwrap(), (addresses(&[]), true));
        assert_eq!(read("{}", &[stun("stun:127.0.0.1")]).unwrap(), (addresses(&[]), true));
        assert_eq!(read("{}", &[stun(" ")]).unwrap(), (addresses(&[]), false));
        assert_eq!(
            read("{}", &[stun("turn:a.example")]).unwrap_err(),
            "Invalid entry in GEYSER_STUN_SERVERS: Expected a stun:host[:port] URL, got turn:a.example"
        );
        // Wherever STUN would be of no use, it is not asked
        let given = stun("stun:127.0.0.1");
        assert_eq!(read(listed, &[given]).unwrap(), (addresses(&["198.51.100.1", "a.example"]), false));
        let off = "bedrock: { signaling: { stun-discovery: false } }";
        assert_eq!(read(off, &[given]).unwrap(), (addresses(&[]), false));
        let relayed = "advanced: { bedrock: { webrtc-proxy-protocol-relays: [10.0.0.1] } }";
        assert_eq!(read(relayed, &[given]).unwrap(), (addresses(&[]), false));

        let given = (ADVERTISE_ADDRESSES, "203.0.113.1, 203.0.113.2:19133,");
        assert_eq!(read(listed, &[given]).unwrap(), (addresses(&["203.0.113.1", "203.0.113.2:19133"]), false));
        assert_eq!(read(listed, &[(ADVERTISE_ADDRESSES, " ,")]).unwrap().0, addresses(&["198.51.100.1", "a.example"]));
    }

    /// Ported from: org/geysermc/geyser/network/bedrock/nethernet/AdditionalHeadersTest.java
    #[test]
    fn reads_additional_headers() {
        for (entries, headers) in [
            (" X-A: 1 , X-B:a:b", &[("X-A", "1"), ("X-B", "a:b")][..]),
            ("Cache-Control: no-cache, no-store, X-A: 1", &[("Cache-Control", "no-cache, no-store"), ("X-A", "1")]),
            ("Alt-Svc: h3=\":443\", h2=\":443\"", &[("Alt-Svc", "h3=\":443\", h2=\":443\"")]),
            ("X-A: 1, X-A: 2", &[("X-A", "1, 2")]),
            ("X-A:, 2", &[("X-A", "2")]),
            (" , ", &[]),
        ] {
            let expected: Vec<_> = headers.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect();
            assert_eq!(additional_headers(entries).unwrap(), expected, "{entries}");
        }
        assert_eq!(additional_headers("no-store, X-A: 1").unwrap_err(), "\"no-store\" is not \"Name: value\"");
        assert!(additional_headers(": 1").is_err());

        let read = |value: &'static str| response_headers(move |_| Some(value.to_owned()));
        read("X-A: 1").unwrap();
        assert_eq!(
            read("Connection: close").unwrap_err().to_string(),
            "Invalid entry in GEYSER_ADDITIONAL_HEADERS: Signaling sets the Connection header itself"
        );
    }

    #[tokio::test]
    async fn serves_https_with_the_files_next_to_the_config() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let folder = tempfile::tempdir().unwrap();
        let made = rcgen::generate_simple_self_signed(["localhost".to_owned()]).unwrap();
        std::fs::write(folder.path().join("chain.pem"), made.cert.pem()).unwrap();
        std::fs::write(folder.path().join("key.pem"), made.signing_key.serialize_pem()).unwrap();
        let mut config = config(
            "bedrock: { address: '127.0.0.1:0', signaling: { stun-discovery: false, builtin: { https: { certificate: \
             chain.pem, private-key: key.pem } } } }",
        );
        config.advanced.bedrock.validate_bedrock_login = false;
        let policy = Arc::new(PrivacyPolicy::new(false));
        let listener = bind(Arc::new(config.clone()), folder.path(), policy.clone()).await.unwrap();
        let mut plain = tokio::net::TcpStream::connect(listener.signaling_address()).await.unwrap();
        plain.write_all(b"GET /v1/join HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n").await.unwrap();
        let mut answer = String::new();
        plain.read_to_string(&mut answer).await.unwrap();
        assert!(answer.starts_with("HTTP/1.1 426 "), "{answer}");

        // A password that is a missing file, and a keystore that is none
        config.bedrock.signaling.builtin.https.password = "file:absent".to_owned();
        let refused = bind(Arc::new(config.clone()), folder.path(), policy.clone()).await.err().unwrap();
        assert!(format!("{refused:#}").contains("Could not read the secret"), "{refused:#}");
        config.bedrock.signaling.builtin.https.password.clear();
        config.bedrock.signaling.builtin.https.private_key.clear();
        let refused = bind(Arc::new(config), folder.path(), policy).await.err().unwrap();
        assert!(format!("{refused:#}").contains("Cannot read the TLS keystore"), "{refused:#}");
    }

    #[tokio::test]
    async fn needs_a_second_udp_port_for_both() {
        let mut config = GeyserConfig::default();
        config.bedrock.transport = geyserite_api::Transport::Both;
        let folder = tempfile::tempdir().unwrap();
        for webrtc_port in [0, config.bedrock.address.port()] {
            config.bedrock.webrtc_port = webrtc_port;
            let error = bind(Arc::new(config.clone()), folder.path(), Arc::new(PrivacyPolicy::new(false)))
                .await
                .err()
                .expect("both on one port");
            assert!(error.to_string().contains("both are set to 19132"), "{error}");
        }
    }
}
