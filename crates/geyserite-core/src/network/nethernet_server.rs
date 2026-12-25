//! The NetherNet (WebRTC) side of the Bedrock server, with built-in signaling.
//!
//! Ported from: org/geysermc/geyser/network/bedrock/nethernet/NetherNetServer.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/bedrock/nethernet/NetherNetServer.java
//!
//! Signaling listens on the Bedrock port over TCP, WebRTC on "webrtc-port" over UDP, or on the
//! Bedrock port if that is 0. The signing identity lives in the "nethernet" folder next to the
//! config. The external signaling service, HTTPS, STUN and PROXY protocol are not ported. A config
//! that cannot work without them is refused.

use std::future::Future;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;

use anyhow::{bail, Context};
use bedrock_protocol_rs::network::nethernet::{
    AnyToken, Claims, JoinFailure, NetherNetConfig, NetherNetListener, OperatorIdentity, TokenTrust,
};
use geyserite_api::SignalingMode;
use tracing::{info, warn};

use super::bedrock_ping_handler;
use crate::auth::validate_full_token;
use crate::config::GeyserConfig;
use crate::constants::NAME;
use crate::geyser::Geyser;
use crate::privacy::PrivacyPolicy;

/// How much of a name an unverified client claims ends up in the log.
const MAX_LOGGED_NAME: usize = 32;

/// Starts listening as the config says.
pub(super) async fn bind(
    geyser: &'static Geyser,
    config: &GeyserConfig,
    address: SocketAddr,
) -> anyhow::Result<NetherNetListener> {
    let bedrock = &config.bedrock;
    let webrtc_port = webrtc_port(config)?;
    warn_about_stun(config);
    if address.ip().is_loopback() {
        // ICE binds to this address too, and clients never offer loopback candidates
        warn!(
            "The Bedrock \"address\" {} is a loopback address which only accepts connections from this machine. \
             NetherNet cannot work that way: every player will time out, including ones on this machine. Set \
             \"address\" in the \"bedrock\" section to 0.0.0.0, or to this machine's local network address.",
            address.ip()
        );
    }

    let identity_file = geyser.config_folder().join("nethernet").join("identity.pem");
    // Created on the first start and kept afterwards, as clients pin its public key
    let identity = OperatorIdentity::load_or_create(
        &identity_file,
        &format!("{NAME}-{}", config.gameplay.server_name),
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

    let privacy_policy = geyser.privacy_policy().clone();
    let listener = NetherNetListener::bind(NetherNetConfig {
        signaling_address: address,
        webrtc_port,
        advertised_addresses,
        identity,
        trust,
        status: Box::new(move |client| bedrock_ping_handler::on_query(geyser, client)),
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

/// The UDP port for WebRTC, which RakNet cannot have as well.
fn webrtc_port(config: &GeyserConfig) -> anyhow::Result<u16> {
    let bedrock = &config.bedrock;
    let port = if bedrock.webrtc_port == 0 { bedrock.port } else { bedrock.webrtc_port };
    if bedrock.transport.raknet() && port == bedrock.port {
        bail!(
            "NetherNet will not start! With the \"both\" transport, RakNet and NetherNet each need their own UDP \
             port, but both are set to {port}. Set \"webrtc-port\" in the \"bedrock\" section to a different \
             available port."
        );
    }
    Ok(port)
}

/// STUN discovery is on by default, and most servers work without it.
fn warn_about_stun(config: &GeyserConfig) {
    let signaling = &config.bedrock.signaling;
    if signaling.stun_discovery && signaling.advertise_addresses.iter().all(|address| address.trim().is_empty()) {
        warn!(
            "Geyserite cannot ask STUN servers for the public address of this machine yet. If players reach it through a \
             router, list the public address in \"advertise-addresses\" under \"bedrock.signaling\". Set \
             \"stun-discovery\" there to false to hide this message."
        );
    }
}

/// Fails on settings that players could not join with, naming what to change.
pub(super) fn refuse_unsupported(config: &GeyserConfig) -> anyhow::Result<()> {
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
    // RakNet can be behind them, signaling can't
    let proxies_only = advanced.use_haproxy_protocol() && !config.bedrock.transport.raknet();
    for (setting, used) in [
        ("advanced.bedrock.haproxy-protocol-whitelisted-ips", proxies_only),
        ("advanced.bedrock.signaling-trusted-proxies", !advanced.signaling_trusted_proxies.is_empty()),
        ("advanced.bedrock.webrtc-proxy-protocol-relays", !advanced.webrtc_proxy_protocol_relays.is_empty()),
        ("advanced.bedrock.prefer-signaling-proxy-address", advanced.prefer_signaling_proxy_address),
    ] {
        if used {
            bail!(
                "\"{setting}\" is set, but Geyserite does not support proxies in front of it yet. Remove it and let \
                 players connect directly."
            );
        }
    }
    if std::env::var_os("GEYSER_ADDITIONAL_HEADERS").is_some() {
        warn!("GEYSER_ADDITIONAL_HEADERS is ignored, as Geyserite does not support it yet.");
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
            ("bedrock: { signaling: { builtin: { https: { certificate: a.pem } } } }", "bedrock.signaling.builtin.https"),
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
    fn takes_the_default() {
        assert_eq!(refusal("{}"), None);
    }

    #[test]
    fn needs_a_second_udp_port_for_both() {
        let mut config = GeyserConfig::default();
        assert_eq!(webrtc_port(&config).unwrap(), 19132);
        config.bedrock.transport = geyserite_api::Transport::Both;
        for port in [0, 19132] {
            config.bedrock.webrtc_port = port;
            let error = webrtc_port(&config).unwrap_err().to_string();
            assert!(error.contains("both are set to 19132"), "{error}");
        }
        config.bedrock.webrtc_port = 19133;
        assert_eq!(webrtc_port(&config).unwrap(), 19133);
    }
}
