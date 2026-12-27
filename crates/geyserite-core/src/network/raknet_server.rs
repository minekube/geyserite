//! RakNet as configured: its limits, and which proxies may speak for a client.
//!
//! Ported from: org/geysermc/geyser/network/RaknetServer.java
//! Ported from: org/geysermc/geyser/network/bedrock/raknet/RakConnectionRequestHandler.java
//! Ported from: org/geysermc/geyser/network/bedrock/raknet/RakServerInitializer.java
//! Ported from: org/geysermc/geyser/network/bedrock/raknet/Bootstraps.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/RaknetServer.java
//!
//! What Java reads from system properties comes from environment variables here, such as
//! `GEYSER_RAK_PACKET_LIMIT` for `Geyser.RakPacketLimit`.

use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

use bedrock_protocol_rs::network::{
    limit_unfinished_bytes, unfinished_bytes, ConnectionError, CookieMode, IpRangeSet, Listener, ListenerConfig,
    RakNetConfig, Throttle,
};
use tracing::{debug, warn};

use super::{bedrock_ping_handler, connection_requests, receive_buffers, trusted_proxies};
use crate::config::GeyserConfig;
use crate::geyser::Geyser;

/// Connections one address may hold, unless configured.
const MAX_CONNECTIONS_PER_ADDRESS: u32 = 10;
/// How many of them it may open within [`CONNECT_WINDOW`].
const MAX_CONNECTS: u32 = 3;
const CONNECT_WINDOW: Duration = Duration::from_secs(4);

/// How much of messages that are not complete yet all clients together may have. The largest message has 8 MiB.
fn max_unfinished_bytes(memory_limit: u64) -> usize {
    usize::try_from(memory_limit / 8).unwrap_or(usize::MAX).max(8 * 1024 * 1024)
}

/// Starts listening. Counts every client that asks to connect in `attempts`.
pub(super) async fn bind(
    geyser: &'static Geyser,
    config: &GeyserConfig,
    address: SocketAddr,
    attempts: Arc<AtomicU32>,
) -> Result<Listener, ConnectionError> {
    let bedrock = &config.advanced.bedrock;
    if let Some(limit) = crate::memory::limit() {
        // However little is free, they always get this much
        limit_unfinished_bytes(max_unfinished_bytes(limit), || {
            let most = crate::memory::limit().map_or(usize::MAX, |limit| max_unfinished_bytes(limit).saturating_mul(3));
            crate::memory::room(unfinished_bytes(), most)
        });
    }
    let senders = Senders::read(&bedrock.haproxy_protocol_whitelisted_ips).await;
    let proxied = senders.proxied();
    let transport = ListenerConfig {
        proxy_protocol: proxied,
        receive_buffer: receive_buffers::for_clients().unwrap_or(ListenerConfig::default().receive_buffer),
        ..limits(config, |name| std::env::var(name).ok())
    };
    debug!(
        "Setting the RakNet MTU to {}, the packet limit to {}, the global packet limit to {}, cookies to {:?} and the \
         connection limit to {:?}",
        transport.max_mtu,
        transport.packet_limit,
        transport.global_packet_limit,
        transport.cookie_mode,
        transport.throttle
    );
    let listener = Listener::bind(
        address,
        RakNetConfig {
            transport,
            broadcast_port: bedrock.broadcast_port,
            status: Box::new(move |client| bedrock_ping_handler::on_query(geyser, client)),
            is_proxy: Box::new(move |sender| senders.admit(sender)),
            accepts: Box::new(move |sender, client| {
                attempts.fetch_add(1, Ordering::Relaxed);
                connection_requests::accept(geyser, client, proxied.then_some(sender), None)
            }),
        },
    )
    .await?;
    debug!("Listen thread count: {}", listener.sockets());
    Ok(listener)
}

/// How many sockets share the port. Other systems than Linux let them, but then one gets all players.
///
/// Ported from: `Bootstraps.isReusePortAvailable` and the constructor of `RaknetServer`
fn sockets(listen_count: Option<String>, spreads_players: bool) -> usize {
    if !spreads_players {
        return 1;
    }
    positive_or_default("GEYSER_LISTEN_COUNT", listen_count, 1) as usize
}

/// Who may send to RakNet.
enum Senders {
    Anyone,
    /// Only proxies, which tell the address of each client with a PROXY protocol header.
    Proxies(IpRangeSet),
}

impl Senders {
    /// Listed proxies turn PROXY protocol on. A list of typos or unreachable URLs does too, and then
    /// nobody gets in.
    async fn read(listed: &[String]) -> Self {
        if listed.iter().all(|entry| entry.trim().is_empty()) {
            return Self::Anyone;
        }
        let trusted = trusted_proxies::parse(listed).await;
        if trusted.is_empty() {
            warn!(
                "None of the proxies in \"haproxy-protocol-whitelisted-ips\" could be read, so every RakNet connection \
                 is refused until the list is fixed."
            );
        }
        Self::Proxies(trusted)
    }

    fn proxied(&self) -> bool {
        matches!(self, Self::Proxies(_))
    }

    fn admit(&self, sender: IpAddr) -> bool {
        match self {
            Self::Anyone => true,
            Self::Proxies(trusted) => trusted.contains(sender),
        }
    }
}

/// What RakNet takes from clients. `property` looks up an environment variable.
fn limits(config: &GeyserConfig, property: impl Fn(&str) -> Option<String>) -> ListenerConfig {
    let bedrock = &config.advanced.bedrock;
    let defaults = ListenerConfig::default();
    let positive = |name: &str, default: u32| positive_or_default(name, property(name), default);

    let packet_limit = positive("GEYSER_RAK_PACKET_LIMIT", defaults.packet_limit);
    let throttle = throttle(config, &property);
    ListenerConfig {
        // No client fits in a negative one
        max_mtu: bedrock.mtu.clamp(0, u16::MAX.into()) as u16,
        packet_limit: if throttle.is_none() { 0 } else { packet_limit },
        global_packet_limit: positive("GEYSER_RAK_GLOBAL_PACKET_LIMIT", defaults.global_packet_limit),
        cookie_mode: if is_true(property("GEYSER_RAK_SEND_COOKIE"), true) {
            CookieMode::Active
        } else {
            CookieMode::Invalid
        },
        throttle,
        sockets: sockets(property("GEYSER_LISTEN_COUNT"), cfg!(target_os = "linux")),
        ..defaults
    }
}

/// How many connections one address may have, over RakNet and as many again over NetherNet. `None` if there is no
/// limit. `property` looks up an environment variable.
pub(super) fn throttle(config: &GeyserConfig, property: impl Fn(&str) -> Option<String>) -> Option<Throttle> {
    // Behind WaterdogPE all players share its address
    let shared = config.advanced.bedrock.use_waterdogpe_forwarding;
    if is_true(property("GEYSER_RAK_RATE_LIMITING_DISABLED"), shared) {
        return None;
    }
    let name = "GEYSER_MAX_CONNECTIONS_PER_ADDRESS";
    Some(Throttle {
        max_connections: positive_or_default(name, property(name), MAX_CONNECTIONS_PER_ADDRESS),
        max_connects: MAX_CONNECTS,
        window: CONNECT_WINDOW,
    })
}

/// Java reads everything but "true" as false.
fn is_true(value: Option<String>, default: bool) -> bool {
    value.map_or(default, |value| value.eq_ignore_ascii_case("true"))
}

fn positive_or_default(name: &str, value: Option<String>, default: u32) -> u32 {
    let Some(value) = value else { return default };
    match value.parse::<i32>() {
        Ok(parsed) if parsed > 0 => parsed as u32,
        Ok(_) => {
            warn!("Non-positive integer value for {name}: {value}. Using default value: {default}");
            default
        }
        Err(_) => {
            warn!("Invalid integer value for {name}: {value}. Using default value: {default}");
            default
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_largest_message_always_fits() {
        const MIB: u64 = 1024 * 1024;
        assert_eq!([16, 64, 1024].map(|limit| max_unfinished_bytes(limit * MIB) >> 20), [8, 8, 128]);
    }

    use super::*;

    const PROXY: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(10, 0, 0, 1));
    const PLAYER: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(203, 0, 113, 7));

    async fn senders(listed: &[&str]) -> Senders {
        let listed: Vec<String> = listed.iter().map(ToString::to_string).collect();
        Senders::read(&listed).await
    }

    // Ported from: org/geysermc/geyser/network/RaknetServerTest.java

    #[tokio::test]
    async fn listed_proxies_alone_admit() {
        let senders = senders(&["10.0.0.0/8"]).await;
        assert!(senders.proxied());
        assert!(senders.admit(PROXY));
        assert!(!senders.admit(PLAYER));
    }

    #[tokio::test]
    async fn no_list_admits_everyone() {
        for listed in [&[][..], &[" ", ""][..]] {
            let senders = senders(listed).await;
            assert!(!senders.proxied());
            assert!(senders.admit(PLAYER));
        }
    }

    #[tokio::test]
    async fn a_list_that_parsed_to_nothing_refuses_everyone() {
        // An invalid prefix is skipped without a DNS lookup
        let senders = senders(&["10.0.0.0/99"]).await;
        assert!(senders.proxied());
        assert!(!senders.admit(PROXY));
        assert!(!senders.admit(PLAYER));
    }

    #[test]
    fn limits_clients_as_java_does() {
        let mut config = GeyserConfig::default();
        config.advanced.bedrock.mtu = 1200;
        let default = limits(&config, |_| None);
        assert_eq!((default.max_mtu, default.packet_limit, default.global_packet_limit), (1200, 120, 100_000));
        assert_eq!(default.supported_protocols, [11]);
        assert_eq!(default.cookie_mode, CookieMode::Active);
        let throttle = default.throttle.unwrap();
        assert_eq!((throttle.max_connections, throttle.max_connects), (10, 3));
        assert_eq!(throttle.window, Duration::from_millis(4000));

        for (mtu, limit) in [(-1, 0), (70_000, u16::MAX)] {
            config.advanced.bedrock.mtu = mtu;
            assert_eq!(limits(&config, |_| None).max_mtu, limit);
        }

        config.advanced.bedrock.use_waterdogpe_forwarding = true;
        let behind_waterdog = limits(&config, |_| None);
        assert_eq!((behind_waterdog.packet_limit, behind_waterdog.global_packet_limit), (0, 100_000));
        assert!(behind_waterdog.throttle.is_none());
    }

    #[test]
    fn several_sockets_have_to_be_asked_for() {
        let count = |value: Option<&str>| sockets(value.map(str::to_owned), true);
        assert_eq!([None, Some("4"), Some("0"), Some("-1"), Some("x")].map(count), [1, 4, 1, 1, 1]);
        assert_eq!(sockets(Some("4".to_owned()), false), 1);
        let limits = limits(&GeyserConfig::default(), |name| (name == "GEYSER_LISTEN_COUNT").then(|| "4".to_owned()));
        assert_eq!(limits.sockets, if cfg!(target_os = "linux") { 4 } else { 1 });
    }

    #[test]
    fn takes_limits_from_the_environment() {
        let mut config = GeyserConfig::default();
        config.advanced.bedrock.use_waterdogpe_forwarding = true;
        let set = |values: &'static [(&str, &str)]| {
            limits(&config, move |name| values.iter().find(|(key, _)| *key == name).map(|(_, value)| value.to_string()))
        };
        let changed = set(&[
            ("GEYSER_RAK_PACKET_LIMIT", "300"),
            ("GEYSER_RAK_GLOBAL_PACKET_LIMIT", "5000"),
            ("GEYSER_RAK_SEND_COOKIE", "false"),
            ("GEYSER_MAX_CONNECTIONS_PER_ADDRESS", "50"),
            ("GEYSER_RAK_RATE_LIMITING_DISABLED", "false"),
        ]);
        assert_eq!((changed.packet_limit, changed.global_packet_limit), (300, 5000));
        assert_eq!(changed.cookie_mode, CookieMode::Invalid);
        assert_eq!(changed.throttle.unwrap().max_connections, 50);

        // What makes no sense changes nothing
        let ignored = set(&[
            ("GEYSER_RAK_PACKET_LIMIT", "0"),
            ("GEYSER_RAK_GLOBAL_PACKET_LIMIT", "many"),
            ("GEYSER_RAK_RATE_LIMITING_DISABLED", "FALSE"),
        ]);
        assert_eq!((ignored.packet_limit, ignored.global_packet_limit), (120, 100_000));
    }
}
