//! The NetherNet (WebRTC) side of the Bedrock server: what the config asks for, and built-in signaling.
//!
//! Ported from: org/geysermc/geyser/network/bedrock/nethernet/NetherNetServer.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/bedrock/nethernet/NetherNetServer.java
//!
//! Signaling listens on the Bedrock port over TCP, WebRTC on "webrtc-port" over UDP, or on the
//! Bedrock port if that is 0. The signing identity lives in the "nethernet" folder next to the
//! config. The external signaling service has its own file, and only a config that asks for it starts it.
//! Geyser as a plugin also starts it when built-in signaling cannot have its port. Here the log says what
//! to set instead, as nobody should end up at a service they did not choose.
//!
//! What Java reads from system properties comes from environment variables here, such as
//! `GEYSER_STUN_SERVERS` for `geyserStunServers`.

use std::future::Future;
use std::net::{IpAddr, SocketAddr};
use std::path::Path;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context};
use bedrock_protocol_rs::network::nethernet::{
    AnyToken, Claims, Discovered, Https, JoinFailure, NetherNetConfig, NetherNetListener, OperatorIdentity,
    ResponseHeaders, ServerStatus, StunServers, TokenTrust, WebRtcPort,
};
use geyserite_api::SignalingMode;
use tracing::{debug, error, info, warn};

use super::external_signaling::ExternalSignaling;
use super::server::own_port;
use super::{bedrock_ping_handler, raknet_server, receive_buffers, secret_value, trusted_proxies};
use crate::auth::{prefetch_full_token_keys, validate_full_token};
use crate::config::GeyserConfig;
use crate::constants::NAME;
use crate::geyser::Geyser;
use crate::privacy::PrivacyPolicy;

/// Two operators, as either may be blocked where a server runs.
const DEFAULT_STUN_SERVERS: [&str; 2] = ["stun:stun.cloudflare.com:3478", "stun:stun.l.google.com:19302"];
/// The TCP port of signaling, for hosts that route it on its own instead of on the Bedrock port.
const SIGNALING_PORT: &str = "GEYSER_SIGNALING_PORT";
/// The IP address signaling listens on, for hosts where TCP does not arrive at the address UDP has to use.
const SIGNALING_ADDRESS: &str = "GEYSER_SIGNALING_ADDRESS";
/// Comma separated addresses to use instead of "advertise-addresses".
const ADVERTISE_ADDRESSES: &str = "GEYSER_ADVERTISE_ADDRESSES";
/// Comma separated STUN servers to use instead of the default ones. Empty asks none.
const STUN_SERVERS: &str = "GEYSER_STUN_SERVERS";
/// Comma separated "Name: value" headers to send with every signaling response. Only hosts set it.
const ADDITIONAL_HEADERS: &str = "GEYSER_ADDITIONAL_HEADERS";

/// How much of a name an unverified client claims ends up in the log.
const MAX_LOGGED_NAME: usize = 32;

/// How often at most to warn that addresses reached their limit, as an attacker can reach it all the time.
const THROTTLED_WARNING_INTERVAL: Duration = Duration::from_secs(10 * 60);

/// How NetherNet runs.
#[derive(Clone)]
pub struct NetherNetInfo {
    /// `None` when built-in signaling is not running.
    pub builtin: Option<BuiltinInfo>,
    /// Knows whether it runs.
    pub external: Arc<ExternalSignaling>,
}

/// What built-in signaling tells players.
#[derive(Debug, Clone)]
pub struct BuiltinInfo {
    /// The configured addresses clients get. Without any, they get the ones of this machine and those
    /// STUN discovered.
    pub advertised: Vec<SocketAddr>,
    pub stun: bool,
    discovered: Discovered,
}

impl BuiltinInfo {
    /// The public addresses STUN servers report right now.
    pub fn discovered(&self) -> Vec<SocketAddr> {
        self.discovered.endpoints()
    }
}

/// What to start.
#[derive(Debug)]
pub(super) struct Plan {
    /// Where NetherNet connections arrive, over UDP.
    pub webrtc: SocketAddr,
    /// The addresses to announce, however players find this server.
    pub advertised_addresses: Vec<String>,
    pub builtin: bool,
    pub external: bool,
}

/// Decides what to start. RakNet has `raknet_port`, if it is on. Fails if that could never work.
pub(super) fn plan(config: &GeyserConfig, address: SocketAddr, raknet_port: u16) -> anyhow::Result<Plan> {
    plan_with(config, address, raknet_port, |name| std::env::var(name).ok())
}

/// `property` looks up an environment variable.
fn plan_with(
    config: &GeyserConfig,
    address: SocketAddr,
    raknet_port: u16,
    property: impl Fn(&str) -> Option<String>,
) -> anyhow::Result<Plan> {
    let bedrock = &config.bedrock;
    let advanced = &config.advanced.bedrock;
    let webrtc_port = if bedrock.webrtc_port == 0 { address.port() } else { bedrock.webrtc_port };
    if bedrock.transport.raknet() && webrtc_port == raknet_port {
        bail!(
            "NetherNet will not start! With the \"both\" transport, RakNet and NetherNet each need their own UDP \
             port, but both are set to {webrtc_port}. Set \"webrtc-port\" in the \"bedrock\" section to a different \
             available port."
        );
    }
    if address.ip().is_loopback() {
        // ICE binds to this address too, and clients never offer loopback candidates
        warn!(
            "The Bedrock \"address\" {} is a loopback address which only accepts connections from this machine. \
             NetherNet cannot work that way: every player will time out, including ones on this machine. Set \
             \"address\" in the \"bedrock\" section to 0.0.0.0, or to this machine's local network address.",
            address.ip()
        );
    }

    let mode = bedrock.signaling.mode;
    let builtin = mode != SignalingMode::Nxs;
    let mut external = mode != SignalingMode::Builtin;
    let advertised_addresses = advertised_addresses(config, &property);
    // A proxy can rewrite the answers of built-in signaling to name the relays, but nothing can for the service
    if external && advertised_addresses.is_empty() && !advanced.webrtc_proxy_protocol_relays.is_empty() {
        let refusal = format!(
            "{} will not start! \"webrtc-proxy-protocol-relays\" is set, so \"advertise-addresses\" under \
             \"bedrock.signaling\" has to name the relays players reach this server through.",
            if builtin { "External signaling" } else { "NetherNet" }
        );
        if !builtin {
            bail!(refusal);
        }
        error!("{refusal}");
        external = false;
    }

    if !builtin && property(ADDITIONAL_HEADERS).is_some_and(|headers| !headers.trim().is_empty()) {
        warn!("{ADDITIONAL_HEADERS} is ignored, as built-in signaling is not running.");
    }
    if advanced.prefer_signaling_proxy_address {
        if !builtin {
            warn!("\"prefer-signaling-proxy-address\" does nothing, as built-in signaling is not running.");
        } else if advanced.haproxy_protocol_whitelisted_ips.is_empty() && advanced.signaling_trusted_proxies.is_empty()
        {
            warn!(
                "\"prefer-signaling-proxy-address\" does nothing, as neither \"haproxy-protocol-whitelisted-ips\" nor \
                 \"signaling-trusted-proxies\" lists a proxy in front of built-in signaling."
            );
        }
    }

    Ok(Plan { webrtc: SocketAddr::new(address.ip(), webrtc_port), advertised_addresses, builtin, external })
}

/// Where built-in signaling listens: at the Bedrock address, unless `property` has another one.
pub(super) fn signaling_address(bedrock: SocketAddr, property: impl Fn(&str) -> Option<String>) -> SocketAddr {
    let mut address = own_port(bedrock, SIGNALING_PORT, &property);
    if let Some(value) = property(SIGNALING_ADDRESS).filter(|value| !value.trim().is_empty()) {
        match value.trim().parse::<IpAddr>() {
            Ok(ip) => address.set_ip(ip),
            Err(_) => error!("The address for signaling is no IP address: {value}. Using the Bedrock address."),
        }
    }
    address
}

/// Takes the port of NetherNet connections, for when built-in signaling has not.
pub(super) async fn bind_webrtc(config: &GeyserConfig, plan: &Plan) -> anyhow::Result<Arc<WebRtcPort>> {
    let relays = trusted_proxies::parse(&config.advanced.bedrock.webrtc_proxy_protocol_relays).await;
    let port = Arc::new(WebRtcPort::bind(plan.webrtc, relays)?);
    limit_receive_buffer(&port);
    Ok(port)
}

/// Starts built-in signaling as the config says.
pub(super) async fn bind(
    geyser: &'static Geyser,
    config: &GeyserConfig,
    address: SocketAddr,
    plan: &Plan,
) -> anyhow::Result<(NetherNetListener, BuiltinInfo)> {
    let status = Box::new(move |client| bedrock_ping_handler::on_query(geyser, client));
    listen(config, address, plan, geyser.config_folder(), geyser.privacy_policy().clone(), status).await
}

async fn listen(
    config: &GeyserConfig,
    address: SocketAddr,
    plan: &Plan,
    config_folder: &Path,
    privacy_policy: Arc<PrivacyPolicy>,
    status: Box<dyn Fn(SocketAddr) -> ServerStatus + Send + Sync>,
) -> anyhow::Result<(NetherNetListener, BuiltinInfo)> {
    let advanced = &config.advanced.bedrock;
    let property = |name: &str| std::env::var(name).ok();
    let will_not_start = "Built-in signaling will not start!";
    let stun_servers = stun_servers(config, &plan.advertised_addresses, property).context(will_not_start)?;
    let response_headers = response_headers(property).context(will_not_start)?;
    let https = https(config, config_folder).context("Built-in signaling could not start")?;
    let scheme = if https.is_some() { "https" } else { "http" };

    let identity_file = config_folder.join("nethernet").join("identity.pem");
    // Created on the first start and kept afterwards, as clients pin its public key
    let identity = OperatorIdentity::load_or_create(&identity_file, &format!("{NAME}-{}", config.gameplay.server_name))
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

    let stun = !stun_servers.is_empty();
    let listener = NetherNetListener::bind(NetherNetConfig {
        signaling_address: signaling_address(address, property),
        webrtc_address: plan.webrtc,
        advertised_addresses: plan.advertised_addresses.clone(),
        stun_servers,
        https,
        response_headers,
        forwarded_for_proxies: trusted_proxies::parse(&advanced.signaling_trusted_proxies).await,
        // The same proxies RakNet takes, here for the TCP side
        proxy_protocol_proxies: trusted_proxies::parse(&advanced.haproxy_protocol_whitelisted_ips).await,
        media_relays: trusted_proxies::parse(&advanced.webrtc_proxy_protocol_relays).await,
        prefer_proxied_address: advanced.prefer_signaling_proxy_address,
        // Java never sets it for NetherNet, so that one player can open any number of connections there. Players
        // of the external service aren't limited, as many can have the address of one TURN server
        throttle: raknet_server::throttle(config, property),
        on_join_throttled: Box::new({
            let (privacy_policy, refused) = (privacy_policy.clone(), RefusedJoins::default());
            move |client| {
                debug!("Refused a join from {}: throttled", privacy_policy.address(client));
                if let Some(refused) = refused.count(Instant::now()) {
                    warn!("{}", throttled_warning(refused, privacy_policy.address(client)));
                }
            }
        }),
        identity,
        trust,
        status,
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
    .context(could_not_start(config))?;
    if let Some(port) = listener.port() {
        limit_receive_buffer(&port);
    }

    let signaling = listener.signaling_address();
    if listener.webrtc_port() == signaling.port() {
        info!("Built-in signaling started on {scheme}://{signaling}");
    } else {
        info!(
            "Built-in signaling started on {scheme}://{signaling}, with NetherNet on UDP port {}",
            listener.webrtc_port()
        );
    }
    let info = BuiltinInfo { advertised: listener.advertised().to_vec(), stun, discovered: listener.discovered() };
    Ok((listener, info))
}

fn limit_receive_buffer(port: &WebRtcPort) {
    if let Some(size) = receive_buffers::for_clients() {
        port.set_receive_buffer(size);
    }
}

/// Joins that an address with too many was refused.
#[derive(Default)]
struct RefusedJoins(Mutex<(u64, Option<Instant>)>);

impl RefusedJoins {
    /// Counts one more. Returns how many there were since the last warning if it is time for the next one.
    fn count(&self, now: Instant) -> Option<u64> {
        let mut counted = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (refused, warned) = &mut *counted;
        *refused += 1;
        if warned.is_some_and(|warned| now.saturating_duration_since(warned) < THROTTLED_WARNING_INTERVAL) {
            return None;
        }
        *warned = Some(now);
        Some(std::mem::take(refused))
    }
}

/// Without a limit in Java, nobody expects that players behind a proxy have to share one here.
fn throttled_warning(refused: u64, client: impl std::fmt::Display) -> String {
    format!(
        "Refused {refused} joins over NetherNet, the last one from {client}, as their address has too many connections \
         or joins too often. If a proxy in front of built-in signaling makes all players share its address, list it in \
         \"signaling-trusted-proxies\" or \"haproxy-protocol-whitelisted-ips\". If many players really share one, the \
         environment variable GEYSER_MAX_CONNECTIONS_PER_ADDRESS raises the limit, and \
         GEYSER_RAK_RATE_LIMITING_DISABLED=true turns it off."
    )
}

/// Another program can have the port, like a Java server that uses the same one.
fn could_not_start(config: &GeyserConfig) -> &'static str {
    if config.bedrock.signaling.mode == SignalingMode::Builtin {
        "Built-in signaling could not start, so nobody can join over NetherNet. If another program needs its port, set \
         \"port\" in the \"bedrock\" section to a different one. Or set \"mode\" under \"bedrock.signaling\" to \
         \"nxs\", so that players find this server through the external signaling service set there"
    } else {
        "Built-in signaling could not start"
    }
}

/// Where clients are told to connect to, however they find this server. `property` looks up an environment
/// variable.
fn advertised_addresses(config: &GeyserConfig, property: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let given = entries(property(ADVERTISE_ADDRESSES).unwrap_or_default().split(','));
    if given.is_empty() {
        return entries(config.bedrock.signaling.advertise_addresses.iter().map(String::as_str));
    }
    info!("Advertised addresses set from {ADVERTISE_ADDRESSES}: {}", given.join(", "));
    given
}

/// Whom built-in signaling asks for the public address of this machine.
fn stun_servers(
    config: &GeyserConfig,
    advertised_addresses: &[String],
    property: impl Fn(&str) -> Option<String>,
) -> anyhow::Result<StunServers> {
    // Configured addresses already say what STUN would find, and behind relays it would find this host,
    // which players cannot reach
    let unused = if !config.bedrock.signaling.stun_discovery {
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
    StunServers::parse(&stun_servers).map_err(|error| anyhow!("Invalid entry in {STUN_SERVERS}: {error}"))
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
        Box::pin(prefetch_full_token_keys())
    }

    fn claims<'a>(&'a self, token: &'a str) -> Pin<Box<dyn Future<Output = Result<Claims, String>> + Send + 'a>> {
        Box::pin(async move {
            validate_full_token(token).await.map_err(|error| error.to_string())?;
            AnyToken.claims(token).await
        })
    }
}

#[cfg(test)]
mod tests {
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine;

    use super::*;

    fn config(yaml: &str) -> GeyserConfig {
        serde_yaml::from_str(yaml).unwrap()
    }

    /// On a free port of this machine
    async fn listen_in(folder: &Path, config: &GeyserConfig) -> anyhow::Result<(NetherNetListener, BuiltinInfo)> {
        listen_on(folder, config, SocketAddr::from(([127, 0, 0, 1], 0))).await
    }

    async fn listen_on(
        folder: &Path,
        config: &GeyserConfig,
        address: SocketAddr,
    ) -> anyhow::Result<(NetherNetListener, BuiltinInfo)> {
        let status = Box::new(|_| unreachable!("nobody asks"));
        let plan = plan(config, address, address.port())?;
        listen(config, address, &plan, folder, Arc::new(PrivacyPolicy::new(false)), status).await
    }

    #[test]
    fn only_a_mode_that_names_the_external_service_starts_it() {
        let address: SocketAddr = "192.0.2.1:19132".parse().unwrap();
        let starts = |yaml: &str| {
            plan_with(&config(yaml), address, address.port(), |_| None).map(|plan| (plan.builtin, plan.external))
        };
        assert_eq!(starts("{}").unwrap(), (true, false));
        assert_eq!(starts("bedrock: { signaling: { mode: builtin, nxs: { token: secret } } }").unwrap(), (true, false));
        assert_eq!(starts("bedrock: { signaling: { mode: nxs } }").unwrap(), (false, true));
        assert_eq!(starts("bedrock: { signaling: { mode: hybrid } }").unwrap(), (true, true));

        // Nothing can put the relays into what the service tells players
        let relayed = |mode| {
            format!(
                "{{ bedrock: {{ signaling: {{ mode: {mode} }} }}, \
                 advanced: {{ bedrock: {{ webrtc-proxy-protocol-relays: [10.0.0.1] }} }} }}"
            )
        };
        assert_eq!(starts(&relayed("builtin")).unwrap(), (true, false));
        assert_eq!(starts(&relayed("hybrid")).unwrap(), (true, false));
        let refusal = starts(&relayed("nxs")).unwrap_err().to_string();
        assert!(refusal.starts_with("NetherNet will not start! \"webrtc-proxy-protocol-relays\""), "{refusal}");
        let names_them = |name: &str| (name == ADVERTISE_ADDRESSES).then(|| "198.51.100.1".to_owned());
        let plan = plan_with(&config(&relayed("nxs")), address, address.port(), names_them).unwrap();
        assert!(plan.external);
        assert_eq!(plan.advertised_addresses, ["198.51.100.1"]);
        assert_eq!(plan.webrtc, address);
    }

    #[tokio::test]
    async fn a_port_in_use_is_no_reason_to_contact_the_service() {
        let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let folder = tempfile::tempdir().unwrap();
        let config = config("bedrock: { signaling: { stun-discovery: false } }");
        let refused = listen_on(folder.path(), &config, taken.local_addr().unwrap()).await.err().unwrap();
        let refused = format!("{refused:#}");
        assert!(refused.contains("set \"mode\" under \"bedrock.signaling\" to \"nxs\""), "{refused}");
        assert!(!folder.path().join("nethernet/provider-state").exists());
    }

    #[test]
    fn announces_what_is_configured_or_else_what_stun_finds() {
        let read = |yaml: &str, given: &[(&str, &str)]| {
            let property =
                |name: &str| given.iter().find(|(known, _)| *known == name).map(|(_, value)| value.to_string());
            let addresses = advertised_addresses(&config(yaml), property);
            stun_servers(&config(yaml), &addresses, property)
                .map(|servers| (addresses, !servers.is_empty()))
                .map_err(|error| error.to_string())
        };
        let addresses = |listed: &[&str]| listed.iter().map(ToString::to_string).collect::<Vec<_>>();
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
            "bedrock: { signaling: { stun-discovery: false, builtin: { https: { certificate: \
             chain.pem, private-key: key.pem } } } }",
        );
        config.advanced.bedrock.validate_bedrock_login = false;
        let (listener, info) = listen_in(folder.path(), &config).await.unwrap();
        assert!(!info.stun);
        assert_eq!(info.advertised, [SocketAddr::from(([127, 0, 0, 1], listener.webrtc_port()))]);
        let mut plain = tokio::net::TcpStream::connect(listener.signaling_address()).await.unwrap();
        plain.write_all(b"GET /v1/join HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n").await.unwrap();
        let mut answer = String::new();
        plain.read_to_string(&mut answer).await.unwrap();
        assert!(answer.starts_with("HTTP/1.1 426 "), "{answer}");

        // A password that is a missing file, and a keystore that is none
        config.bedrock.signaling.builtin.https.password = "file:absent".to_owned();
        let refused = listen_in(folder.path(), &config).await.err().unwrap();
        assert!(format!("{refused:#}").contains("Could not read the secret"), "{refused:#}");
        config.bedrock.signaling.builtin.https.password.clear();
        config.bedrock.signaling.builtin.https.private_key.clear();
        let refused = listen_in(folder.path(), &config).await.err().unwrap();
        assert!(format!("{refused:#}").contains("Cannot read the TLS keystore"), "{refused:#}");
    }

    #[test]
    fn signaling_can_have_an_address_and_a_port_of_its_own() {
        let bedrock: SocketAddr = "192.0.2.1:19132".parse().unwrap();
        for (address, port, expected) in [
            (None, None, "192.0.2.1:19132"),
            (Some(" "), Some("19140"), "192.0.2.1:19140"),
            (Some("0.0.0.0"), None, "0.0.0.0:19132"),
            (Some("::"), Some("19140"), "[::]:19140"),
            (Some(""), None, "192.0.2.1:19132"),
            (Some("udp.example"), None, "192.0.2.1:19132"),
        ] {
            let property = |name: &str| match name {
                SIGNALING_ADDRESS => address.map(str::to_owned),
                SIGNALING_PORT => port.map(str::to_owned),
                _ => None,
            };
            assert_eq!(signaling_address(bedrock, property), expected.parse().unwrap(), "{address:?} {port:?}");
        }
    }

    #[test]
    fn warns_now_and_then_about_refused_joins() {
        let (refused, start) = (RefusedJoins::default(), Instant::now());
        assert_eq!(refused.count(start), Some(1));
        for _ in 0..3 {
            assert_eq!(refused.count(start + THROTTLED_WARNING_INTERVAL / 2), None);
        }
        assert_eq!(refused.count(start + THROTTLED_WARNING_INTERVAL), Some(4));
        assert_eq!(refused.count(start + THROTTLED_WARNING_INTERVAL), None);
    }

    #[tokio::test]
    async fn an_address_can_only_join_as_often_as_over_raknet() {
        use bedrock_protocol_rs::network::Connection;
        use p384::elliptic_curve::Generate;
        use p384::pkcs8::EncodePublicKey;

        for shared in [false, true] {
            let folder = tempfile::tempdir().unwrap();
            let mut config = config("bedrock: { signaling: { stun-discovery: false } }");
            config.advanced.bedrock.validate_bedrock_login = false;
            config.advanced.bedrock.use_waterdogpe_forwarding = shared;
            let (listener, _) = listen_in(folder.path(), &config).await.unwrap();
            let mut joined = Vec::new();
            for _ in 0..4 {
                let key = p384::ecdsa::SigningKey::generate();
                let public_key = key.verifying_key().to_public_key_der().unwrap();
                let claims = serde_json::json!({
                    "xname": "Alex",
                    "xid": "2535400000000001",
                    "cpk": STANDARD.encode(public_key.as_bytes()),
                    "exp": u32::MAX,
                });
                let claims = claims.as_object().unwrap();
                joined.push(Connection::connect_nethernet(listener.signaling_address(), &key, claims).await);
            }
            let refused = joined.pop().unwrap();
            assert!(joined.iter().all(Result::is_ok));
            assert_eq!(refused.is_ok(), shared, "{:?}", refused.err());
        }
    }

    #[test]
    fn needs_a_second_udp_port_for_both() {
        let mut config = GeyserConfig::default();
        config.bedrock.transport = geyserite_api::Transport::Both;
        for webrtc_port in [0, 19132] {
            config.bedrock.webrtc_port = webrtc_port;
            let error = plan(&config, SocketAddr::from(([127, 0, 0, 1], 19132)), 19132).expect_err("both on one port");
            assert!(error.to_string().contains("both are set to 19132"), "{error}");
            // Unless RakNet has a port of its own
            let elsewhere = plan(&config, SocketAddr::from(([127, 0, 0, 1], 19132)), 19140).unwrap();
            assert_eq!(elsewhere.webrtc.port(), 19132);
        }
    }
}
