//! The NetherNet (WebRTC) side of the Bedrock server, with built-in signaling.
//!
//! Ported from: org/geysermc/geyser/network/bedrock/nethernet/NetherNetServer.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/bedrock/nethernet/NetherNetServer.java
//!
//! Signaling listens on the Bedrock port over TCP, WebRTC on "webrtc-port" over UDP, or on the
//! Bedrock port if that is 0. The signing identity lives in the "nethernet" folder next to the
//! config. The external signaling service, HTTPS, STUN and PROXY protocol are not ported, and a
//! config that asks for them is refused.

use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;

use anyhow::{bail, Context};
use bedrock_protocol_rs::network::nethernet::{
    AnyToken, Claims, JoinFailure, NetherNetConfig, NetherNetListener, OperatorIdentity, TokenTrust,
};
use geyserite_api::SignalingMode;
use tracing::{info, warn};

use super::bedrock_ping_handler;
use super::server::SERVER_NAME;
use crate::auth::validate_full_token;
use crate::config::GeyserConfig;
use crate::geyser::Geyser;
use crate::privacy::PrivacyPolicy;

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

    let trust: Arc<dyn TokenTrust> = if config.advanced.bedrock.validate_bedrock_login {
        Arc::new(MinecraftAuth)
    } else {
        // Behind a proxy the peer is the proxy, signing its own assertion
        Arc::new(AnyToken)
    };
    let mut advertised_addresses: Vec<String> = Vec::new();
    for address in bedrock.signaling.advertise_addresses.iter().map(|address| address.trim()) {
        if !address.is_empty() && !advertised_addresses.iter().any(|listed| listed == address) {
            advertised_addresses.push(address.to_owned());
        }
    }

    let status_config = config.clone();
    let listener = NetherNetListener::bind(NetherNetConfig {
        signaling_address: bedrock.address,
        webrtc_port,
        advertised_addresses,
        identity,
        trust,
        status: Box::new(move || {
            let players = Geyser::try_instance().map_or(0, |geyser| geyser.session_manager().session_count());
            bedrock_ping_handler::on_query(&status_config, u32::try_from(players).unwrap_or(u32::MAX))
        }),
        on_join_failed: Box::new(move |failure| {
            warn!("{}", failure.message(&who(&failure, &privacy_policy)));
        }),
    })
    .await
    .context("Built-in signaling could not start")?;

    let signaling = listener.signaling_address();
    if listener.webrtc_port() == signaling.port() {
        info!("Built-in signaling started on http://{signaling}");
    } else {
        info!(
            "Built-in signaling started on http://{signaling}, with NetherNet on UDP port {}",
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

/// Fails on settings that would be ignored otherwise, naming what to change.
fn refuse_unsupported(config: &GeyserConfig) -> anyhow::Result<()> {
    let signaling = &config.bedrock.signaling;
    let advanced = &config.advanced.bedrock;
    if signaling.mode != SignalingMode::Builtin {
        bail!(
            "\"bedrock.signaling.mode\" asks for the external signaling service, which Geyserite does not support yet. \
             Set it to \"builtin\"."
        );
    }
    if !signaling.builtin.https.certificate.trim().is_empty() {
        bail!(
            "\"bedrock.signaling.builtin.https\" is set, but Geyserite only serves signaling over HTTP yet. Remove the \
             certificate."
        );
    }
    if signaling.stun_discovery && signaling.advertise_addresses.iter().all(|address| address.trim().is_empty()) {
        bail!(
            "\"bedrock.signaling.stun-discovery\" is on, but Geyserite cannot ask STUN servers yet. Turn it off, and if \
             players reach this server through a router, list its public address in \"advertise-addresses\"."
        );
    }
    for (setting, used) in [
        ("bedrock.enable_proxy_protocol", config.bedrock.enable_proxy_protocol),
        ("advanced.bedrock.use-haproxy-protocol", advanced.use_haproxy_protocol),
        ("advanced.bedrock.haproxy-protocol-whitelisted-ips", !advanced.haproxy_protocol_whitelisted_ips.is_empty()),
        ("advanced.bedrock.signaling-trusted-proxies", !advanced.signaling_trusted_proxies.is_empty()),
        ("advanced.bedrock.webrtc-proxy-protocol-relays", !advanced.webrtc_proxy_protocol_relays.is_empty()),
        ("advanced.bedrock.prefer-signaling-proxy-address", advanced.prefer_signaling_proxy_address),
    ] {
        if used {
            bail!(
                "\"{setting}\" is set, but Geyserite does not support proxies in front of NetherNet yet. Remove it and \
                 let players connect directly."
            );
        }
    }
    Ok(())
}

/// What to call a player whose join failed. The name comes from a token that may be made up.
fn who(failure: &JoinFailure, privacy_policy: &PrivacyPolicy) -> String {
    let name: String = failure
        .player
        .iter()
        .filter(|_| privacy_policy.allows_player_details())
        .flat_map(|name| name.chars())
        .filter(|letter| !letter.is_control())
        .take(MAX_LOGGED_NAME)
        .collect();
    if name.trim().is_empty() {
        "A player".to_owned()
    } else {
        name
    }
}

/// Trusts tokens Minecraft's authorization service signed.
struct MinecraftAuth;

impl TokenTrust for MinecraftAuth {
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

    fn refusal(yaml: &str) -> Option<String> {
        let config: GeyserConfig = serde_yaml::from_str(yaml).unwrap();
        refuse_unsupported(&config).err().map(|error| error.to_string())
    }

    #[test]
    fn refuses_what_it_would_ignore() {
        for (yaml, setting) in [
            ("bedrock: { signaling: { mode: nxs } }", "bedrock.signaling.mode"),
            ("bedrock: { signaling: { mode: hybrid } }", "bedrock.signaling.mode"),
            ("bedrock: { signaling: { stun-discovery: true } }", "bedrock.signaling.stun-discovery"),
            ("bedrock: { signaling: { builtin: { https: { certificate: a.pem } } } }", "bedrock.signaling.builtin.https"),
            ("bedrock: { enable_proxy_protocol: true }", "bedrock.enable_proxy_protocol"),
            ("advanced: { bedrock: { use-haproxy-protocol: true } }", "advanced.bedrock.use-haproxy-protocol"),
            (
                "advanced: { bedrock: { haproxy-protocol-whitelisted-ips: [10.0.0.1] } }",
                "advanced.bedrock.haproxy-protocol-whitelisted-ips",
            ),
            (
                "advanced: { bedrock: { signaling-trusted-proxies: [10.0.0.1] } }",
                "advanced.bedrock.signaling-trusted-proxies",
            ),
            (
                "advanced: { bedrock: { webrtc-proxy-protocol-relays: [10.0.0.1] } }",
                "advanced.bedrock.webrtc-proxy-protocol-relays",
            ),
            (
                "advanced: { bedrock: { prefer-signaling-proxy-address: true } }",
                "advanced.bedrock.prefer-signaling-proxy-address",
            ),
        ] {
            let refusal = refusal(yaml).unwrap_or_else(|| panic!("accepted {yaml}"));
            assert!(refusal.starts_with(&format!("\"{setting}\"")), "{refusal}");
        }
    }

    #[test]
    fn takes_what_java_would_not_use_either() {
        assert_eq!(refusal("{}"), None);
        // With advertised addresses, STUN is not asked
        let configured = "bedrock: { signaling: { stun-discovery: true, advertise-addresses: [198.51.100.1] } }";
        assert_eq!(refusal(configured), None);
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
