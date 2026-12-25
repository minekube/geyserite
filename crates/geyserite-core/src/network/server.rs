//! Accepts Bedrock players.
//!
//! Ported from: org/geysermc/geyser/network/RaknetServer.java
//! Ported from: org/geysermc/geyser/network/ConnectionRequests.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/RaknetServer.java

use std::future::Future;
use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

use bedrock_protocol_rs::network::nethernet::NetherNetListener;
use bedrock_protocol_rs::network::{Connection, ConnectionError, Listener};
use geyserite_api::EventBus;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tracing::{debug, error, info, warn};

use super::connection_handler::init_session;
use super::{bedrock_ping_handler, nethernet_server};
use crate::config::GeyserConfig;
use crate::event::ConnectionRequestEvent;
use crate::geyser::Geyser;
use crate::text::GeyserLocale;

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

/// How NetherNet runs.
#[derive(Debug, Clone)]
pub struct NetherNetInfo {
    /// The configured addresses clients get. Without any, they get the ones of this machine.
    pub advertised: Vec<SocketAddr>,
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
        if config.bedrock.transport.raknet() {
            match start_raknet(geyser, config, address).await {
                Ok(mut listener) => {
                    server.ports.push(address);
                    let accepting = server.accepting(geyser);
                    server.tasks.push(tokio::spawn(async move {
                        accepting.run(&mut listener).await;
                        if let Err(error) = listener.stop().await {
                            warn!("Could not stop RakNet: {error}");
                        }
                    }));
                    log_started(&config.bedrock.address, address.port());
                }
                Err(error) => log_failed(&config.bedrock.address, address.port(), &error),
            }
        }

        match nethernet_server::bind(geyser, config, address).await {
            Ok(mut listener) => {
                server.ports.push(SocketAddr::new(address.ip(), listener.webrtc_port()));
                server.nethernet = Some(NetherNetInfo { advertised: listener.advertised().to_vec() });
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

/// What a task needs to accept players.
struct Accepting {
    geyser: &'static Geyser,
    attempts: Arc<AtomicU32>,
    stopped: watch::Receiver<bool>,
}

/// A listener of either kind.
trait Accept: Send {
    fn accept(&mut self) -> impl Future<Output = Result<Connection, ConnectionError>> + Send;
}

impl Accept for Listener {
    fn accept(&mut self) -> impl Future<Output = Result<Connection, ConnectionError>> + Send {
        Listener::accept(self)
    }
}

impl Accept for NetherNetListener {
    fn accept(&mut self) -> impl Future<Output = Result<Connection, ConnectionError>> + Send {
        NetherNetListener::accept(self)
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
                    self.attempts.fetch_add(1, Ordering::Relaxed);
                    if may_connect(self.geyser, connection.address()) {
                        init_session(self.geyser, connection).await;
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

/// Lets extensions refuse a client before it has a session.
fn may_connect(geyser: &Geyser, address: SocketAddr) -> bool {
    let shown = geyser.privacy_policy().address(address);
    let mut event = ConnectionRequestEvent::new(address, None);
    geyser.event_bus().fire(&mut event);
    if event.is_cancelled() {
        debug!("Connection request from {shown} was cancelled using the API!");
        return false;
    }
    debug!("{}", GeyserLocale::get_locale_string_log_args("geyser.network.attempt_connect", &[&shown.to_string()]));
    true
}

async fn start_raknet(
    geyser: &'static Geyser,
    config: &GeyserConfig,
    address: SocketAddr,
) -> Result<Listener, ConnectionError> {
    let bedrock = &config.advanced.bedrock;
    let status = move |client| bedrock_ping_handler::on_query(geyser, client);
    let mut listener = Listener::new_raknet(address, bedrock.mtu, bedrock.broadcast_port, status).await?;
    listener.start().await?;
    Ok(listener)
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
