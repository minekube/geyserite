//! Accepts Bedrock players. Starts and stops the listeners, as `GeyserImpl` does in Java.
//!
//! Ported from: org/geysermc/geyser/network/netty/GeyserServer.java

use std::future::Future;
use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

use bedrock_protocol_rs::network::nethernet::NetherNetListener;
use bedrock_protocol_rs::network::{Connection, ConnectionError, Listener};
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tracing::{debug, error, info, warn};

use super::connection_handler::init_session;
use super::nethernet_server::{self, NetherNetInfo};
use super::{connection_requests, raknet_server};
use crate::config::GeyserConfig;
use crate::geyser::Geyser;
use crate::text::GeyserLocale;

/// The UDP port of RakNet, for hosts that route it on its own instead of on the Bedrock port. Java reads
/// it from the system property `geyserRaknetPort`.
const RAKNET_PORT: &str = "GEYSER_RAKNET_PORT";

/// How long kicked players have to read why.
const LAST_PACKETS: Duration = Duration::from_millis(200);

/// Everything that listens for players. NetherNet always does, RakNet only with the "both" transport.
pub(crate) struct RunningServer {
    connection_attempts: Arc<AtomicU32>,
    nethernet: Option<NetherNetInfo>,
    /// Tells the tasks to stop.
    stop: watch::Sender<bool>,
    tasks: Vec<JoinHandle<()>>,
    /// The UDP ports, which are free once the last connection is gone
    ports: Vec<SocketAddr>,
}

impl RunningServer {
    /// Starts to listen. Fails if nothing could.
    pub async fn start(geyser: &'static Geyser, config: &GeyserConfig) -> anyhow::Result<Self> {
        nethernet_server::refuse_unsupported(config)?;
        let address = config.bedrock.socket_address()?;
        let mut server = Self {
            connection_attempts: Arc::default(),
            nethernet: None,
            stop: watch::Sender::new(false),
            tasks: Vec::new(),
            ports: Vec::new(),
        };

        // RakNet takes the UDP side of the Bedrock port; NetherNet signaling its TCP side, and WebRTC
        // the UDP side too if RakNet is not running
        let raknet = own_port(address, RAKNET_PORT, |name| std::env::var(name).ok());
        if config.bedrock.transport.raknet() {
            match raknet_server::bind(geyser, config, raknet, server.connection_attempts.clone()).await {
                Ok(mut listener) => {
                    server.ports.push(raknet);
                    let accepting = server.accepting(geyser);
                    server.tasks.push(tokio::spawn(async move {
                        accepting.run(&mut listener).await;
                        listener.close().await;
                    }));
                    log_started(&config.bedrock.address, raknet.port());
                }
                Err(error) => log_failed(&config.bedrock.address, raknet.port(), &error),
            }
        }

        match nethernet_server::bind(geyser, config, address, raknet.port()).await {
            Ok((mut listener, info)) => {
                server.ports.push(SocketAddr::new(address.ip(), listener.webrtc_port()));
                server.nethernet = Some(info);
                let accepting = server.accepting(geyser);
                server.tasks.push(tokio::spawn(async move {
                    accepting.run(&mut listener).await;
                    listener.stop();
                }));
            }
            Err(error) if server.tasks.is_empty() => return Err(error),
            Err(error) => error!("{error:#}"),
        }
        Ok(server)
    }

    pub fn connection_attempts(&self) -> u32 {
        self.connection_attempts.load(Ordering::Relaxed)
    }

    pub fn nethernet(&self) -> Option<&NetherNetInfo> {
        self.nethernet.as_ref()
    }

    /// Stops listening and waits until the ports are free, as a reload needs them again.
    pub async fn shutdown(self) {
        tokio::time::sleep(LAST_PACKETS).await;
        self.stop.send_replace(true);
        for task in self.tasks {
            // It only fails if it panicked, which is in the log
            let _ = task.await;
        }
        for port in self.ports {
            for _ in 0..30 {
                if UdpSocket::bind(port).is_ok() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }
    }

    fn accepting(&self, geyser: &'static Geyser) -> Accepting {
        Accepting { geyser, attempts: self.connection_attempts.clone(), stopped: self.stop.subscribe() }
    }
}

/// Where a service listens: on the Bedrock port, unless `property` has a port of its own for it.
pub(super) fn own_port(bedrock: SocketAddr, name: &str, property: impl Fn(&str) -> Option<String>) -> SocketAddr {
    let Some(value) = property(name).filter(|value| !value.is_empty()) else {
        return bedrock;
    };
    match value.parse() {
        Ok(port @ 1..) => SocketAddr::new(bedrock.ip(), port),
        _ => {
            error!("Invalid port in {name}: {value}. It must be between 1 and 65535. Using the Bedrock port.");
            bedrock
        }
    }
}

/// What a task needs to accept players.
struct Accepting {
    geyser: &'static Geyser,
    attempts: Arc<AtomicU32>,
    stopped: watch::Receiver<bool>,
}

/// A listener of either kind.
trait Accept: Send {
    fn accept(&mut self) -> impl Future<Output = Result<Connection, ConnectionError>> + Send;

    /// Lets extensions refuse a client before it has a session.
    fn admits(&self, geyser: &Geyser, attempts: &AtomicU32, connection: &Connection) -> bool;
}

impl Accept for Listener {
    fn accept(&mut self) -> impl Future<Output = Result<Connection, ConnectionError>> + Send {
        Listener::accept(self)
    }

    fn admits(&self, _: &Geyser, _: &AtomicU32, _: &Connection) -> bool {
        // RakNet asked before the handshake already
        true
    }
}

impl Accept for NetherNetListener {
    fn accept(&mut self) -> impl Future<Output = Result<Connection, ConnectionError>> + Send {
        NetherNetListener::accept(self)
    }

    /// Ported from: org/geysermc/geyser/network/bedrock/nethernet/NetherNetChannelInitialiser.java
    fn admits(&self, geyser: &Geyser, attempts: &AtomicU32, connection: &Connection) -> bool {
        attempts.fetch_add(1, Ordering::Relaxed);
        let Some((signaled, reported)) = connection.nethernet_addresses() else {
            return false; // Not a NetherNet connection
        };
        if signaled.address != reported.address {
            let privacy_policy = geyser.privacy_policy();
            let address = privacy_policy.address(signaled.address);
            let via = signaled.via.map(|via| format!(" via {}", privacy_policy.address(via))).unwrap_or_default();
            debug!("NetherNet signaling met {address} ({}{via})", signaled.source);
        }
        let source = reported.source.to_string();
        connection_requests::accept(geyser, reported.address, reported.via, Some(&source))
    }
}

impl Accepting {
    async fn run(mut self, listener: &mut impl Accept) {
        loop {
            let accepted = tokio::select! {
                _ = self.stopped.wait_for(|stopped| *stopped) => return,
                accepted = listener.accept() => accepted,
            };
            match accepted {
                Ok(connection) => {
                    if listener.admits(self.geyser, &self.attempts, &connection) {
                        init_session(self.geyser, connection);
                    } else {
                        connection.close().await;
                    }
                }
                Err(ConnectionError::Closed) => {
                    error!("Nobody can join anymore, as a listener has stopped");
                    return;
                }
                // It can have the address of the client in it
                Err(error) => warn!("Error accepting connection: {}", self.geyser.privacy_policy().detail(&error)),
            }
        }
    }
}

fn log_started(address: &str, port: u16) {
    let port = port.to_string();
    let started = if address == "0.0.0.0" {
        // Some people get confused and try to change it
        GeyserLocale::get_locale_string_log_args("geyser.core.start.ip_suppressed", &[&port])
    } else {
        GeyserLocale::get_locale_string_log_args("geyser.core.start", &[address, &port])
    };
    info!("{started}");
}

fn log_failed(address: &str, port: u16, reason: &ConnectionError) {
    let failed = GeyserLocale::get_locale_string_log_args("geyser.core.fail", &[address, &port.to_string()]);
    error!("{failed} {reason}");
    if address != "0.0.0.0" {
        info!("Suggestion: try setting `address` under `bedrock` in the Geyser config back to 0.0.0.0");
        info!("Then, restart this server.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_can_route_a_service_on_its_own() {
        let bedrock: SocketAddr = "192.0.2.1:19132".parse().unwrap();
        for (given, port) in [(None, 19132), (Some(""), 19132), (Some("8080"), 8080), (Some("0"), 19132), (Some("65536"), 19132)] {
            let address = own_port(bedrock, RAKNET_PORT, |name| {
                assert_eq!(name, "GEYSER_RAKNET_PORT");
                given.map(str::to_owned)
            });
            assert_eq!(address, SocketAddr::new(bedrock.ip(), port), "{given:?}");
        }
    }
}
