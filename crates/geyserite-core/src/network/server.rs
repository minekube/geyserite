//! Accepts Bedrock players. Starts and stops the listeners, as `GeyserImpl` does in Java.
//!
//! Ported from: org/geysermc/geyser/GeyserImpl.java

use std::future::Future;
use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Context;
use bedrock_protocol_rs::network::nethernet::{AddressSource, NetherNetListener, WebRtcPort};
use bedrock_protocol_rs::network::{Connection, ConnectionError, Listener};
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tracing::{debug, error, info, warn};

use super::connection_handler::init_session;
use super::external_signaling::{self, ExternalSignaling};
use super::game_outcome_reporter::GameOutcomeReporter;
use super::health::Probe;
use super::nethernet_server::{self, NetherNetInfo, Plan};
use super::{bedrock_ping_handler, connection_requests, raknet_server};
use crate::config::GeyserConfig;
use crate::geyser::Geyser;
use crate::text::GeyserLocale;

/// The UDP port of RakNet, for hosts that route it on its own instead of on the Bedrock port. Java reads
/// it from the system property `geyserRaknetPort`.
const RAKNET_PORT: &str = "GEYSER_RAKNET_PORT";

/// How long kicked players have to read why.
const LAST_PACKETS: Duration = Duration::from_millis(200);

/// How long the end of the program waits for the server to stop. Docker ends whoever takes longer than
/// 10 seconds.
const LAST_WAIT: Duration = Duration::from_secs(7);
/// How long the ports have to become free.
const PORTS_WAIT: Duration = Duration::from_secs(3);

/// Everything that listens for players. NetherNet always does, RakNet only with the "both" transport.
pub(crate) struct RunningServer {
    connection_attempts: Arc<AtomicU32>,
    nethernet: NetherNetInfo,
    /// Tells the tasks to stop.
    stop: watch::Sender<bool>,
    tasks: Vec<JoinHandle<()>>,
    /// The UDP ports, which are free once the last connection is gone
    ports: Vec<SocketAddr>,
    /// What answers while players can join
    probe: Option<Probe>,
}

impl RunningServer {
    /// Starts to listen. Fails if nothing could.
    pub async fn start(geyser: &'static Geyser, config: &GeyserConfig) -> anyhow::Result<Self> {
        let address = config.bedrock.socket_address()?;
        let mut server = Self {
            connection_attempts: Arc::default(),
            nethernet: NetherNetInfo {
                builtin: None,
                external: Arc::new(ExternalSignaling::new(geyser.config_folder().join("nethernet"))),
            },
            stop: watch::Sender::new(false),
            tasks: Vec::new(),
            ports: Vec::new(),
            probe: None,
        };

        // RakNet takes the UDP side of the Bedrock port; NetherNet signaling its TCP side, and WebRTC
        // the UDP side too if RakNet is not running
        let raknet = own_port(address, RAKNET_PORT, |name| std::env::var(name).ok());
        if config.bedrock.transport.raknet() {
            match raknet_server::bind(geyser, config, raknet, server.connection_attempts.clone()).await {
                Ok(mut listener) => {
                    server.ports.push(raknet);
                    // NetherNet replaces it if it starts too, as its signaling can answer
                    server.probe = Some(Probe::Udp(listener.address()));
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

        let mut failures = server.start_nethernet(geyser, config, address, raknet.port()).await;
        let nothing_runs = if server.tasks.is_empty() { failures.pop() } else { None };
        for failure in failures {
            error!("{failure:#}");
        }
        nothing_runs.map_or(Ok(server), Err)
    }

    /// Starts each way for players to find this server, no matter how the other one goes. Returns what failed.
    async fn start_nethernet(
        &mut self,
        geyser: &'static Geyser,
        config: &GeyserConfig,
        address: SocketAddr,
        raknet_port: u16,
    ) -> Vec<anyhow::Error> {
        let plan = match nethernet_server::plan(config, address, raknet_port) {
            Ok(plan) => plan,
            Err(error) => return vec![error],
        };
        let mut port = None;
        let mut failures = Vec::new();
        if plan.builtin {
            match nethernet_server::bind(geyser, config, address, &plan).await {
                Ok((mut listener, info)) => {
                    port = listener.port();
                    self.ports.push(SocketAddr::new(address.ip(), listener.webrtc_port()));
                    let has_certificate = !config.bedrock.signaling.builtin.https.certificate.trim().is_empty();
                    let probe = if has_certificate { Probe::Https } else { Probe::Http };
                    self.probe = Some(probe(listener.signaling_address()));
                    self.nethernet.builtin = Some(info);
                    let accepting = self.accepting(geyser);
                    self.tasks.push(tokio::spawn(async move {
                        accepting.run(&mut listener).await;
                        listener.stop();
                    }));
                }
                Err(error) => failures.push(error),
            }
        }
        if plan.external {
            let started = self.start_external(geyser, config, plan, port).await;
            failures.extend(started.context("Could not start the external signaling service").err());
        }
        failures
    }

    /// Players the service sends arrive on `port`, or on their own one if nothing has it yet.
    async fn start_external(
        &mut self,
        geyser: &'static Geyser,
        config: &GeyserConfig,
        plan: Plan,
        port: Option<Arc<WebRtcPort>>,
    ) -> anyhow::Result<()> {
        let capacity = bedrock_ping_handler::on_query(geyser, SocketAddr::from(([127, 0, 0, 1], 0))).max_players;
        // First, so that no port is open and the health check doesn't ask for one if they are wrong
        let settings =
            external_signaling::settings(config, geyser.config_folder(), plan.advertised_addresses.clone(), capacity)?;
        let port = match port {
            Some(port) => port,
            None => {
                self.ports.push(plan.webrtc);
                let port = nethernet_server::bind_webrtc(config, &plan).await?;
                self.probe = Some(Probe::Udp(SocketAddr::new(plan.webrtc.ip(), port.number())));
                port
            }
        };
        let external = self.nethernet.external.clone();
        let accepting = self.accepting(geyser);
        let broken = port.broken();
        let mut stop = self.stop.subscribe();
        self.tasks.push(tokio::spawn(async move {
            let accept = |player| accepting.accept_nethernet(player);
            let stopped = async {
                let _ = stop.wait_for(|stopped| *stopped).await;
            };
            let running = external.run(port, settings, || external_signaling::observe(geyser), accept, stopped);
            tokio::select! {
                () = running => {}
                () = broken => geyser.lose_listener(),
            }
        }));
        Ok(())
    }

    pub fn connection_attempts(&self) -> u32 {
        self.connection_attempts.load(Ordering::Relaxed)
    }

    pub fn nethernet(&self) -> &NetherNetInfo {
        &self.nethernet
    }

    pub fn probe(&self) -> Option<Probe> {
        self.probe
    }

    /// Stops listening and waits until the ports are free, as a reload needs them again.
    pub async fn shutdown(self) {
        tokio::time::sleep(LAST_PACKETS).await;
        self.stop.send_replace(true);
        for task in self.tasks {
            // It only fails if it panicked, which is in the log
            let _ = task.await;
        }
        let deadline = Instant::now() + PORTS_WAIT;
        for port in self.ports {
            while UdpSocket::bind(port).is_err() && Instant::now() < deadline {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }
    }

    /// For the end of the program, which cannot wait long. Nothing needs the files and ports after it.
    pub async fn shutdown_for_good(self) {
        if tokio::time::timeout(LAST_WAIT, self.shutdown()).await.is_err() {
            warn!("Not everything has stopped after {} seconds", LAST_WAIT.as_secs());
        }
    }

    fn accepting(&self, geyser: &'static Geyser) -> Accepting {
        Accepting {
            geyser,
            attempts: self.connection_attempts.clone(),
            outcomes: self.nethernet.external.outcomes().clone(),
            stopped: self.stop.subscribe(),
        }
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
    outcomes: Arc<GameOutcomeReporter>,
    stopped: watch::Receiver<bool>,
}

/// Notices when a listener ends that nobody stopped.
struct Listening {
    geyser: &'static Geyser,
    stopped: watch::Receiver<bool>,
}

impl Drop for Listening {
    fn drop(&mut self) {
        // The other side is gone if this server did not start at all
        let was_stopped = *self.stopped.borrow() || self.stopped.has_changed().is_err();
        if !was_stopped {
            self.geyser.lose_listener();
        }
    }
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

    fn admits(&self, geyser: &Geyser, attempts: &AtomicU32, connection: &Connection) -> bool {
        admits_nethernet(geyser, attempts, connection)
    }
}

/// Lets extensions refuse a NetherNet client, however it found this server.
///
/// Ported from: org/geysermc/geyser/network/bedrock/nethernet/NetherNetChannelInitialiser.java
fn admits_nethernet(geyser: &Geyser, attempts: &AtomicU32, connection: &Connection) -> bool {
    attempts.fetch_add(1, Ordering::Relaxed);
    let Some((signaled, reported)) = connection.nethernet_addresses() else {
        return false; // Not a NetherNet connection
    };
    if signaled.source != AddressSource::Unknown && signaled.address != reported.address {
        let privacy_policy = geyser.privacy_policy();
        let address = privacy_policy.address(signaled.address);
        let via = signaled.via.map(|via| format!(" via {}", privacy_policy.address(via))).unwrap_or_default();
        debug!("NetherNet signaling met {address} ({}{via})", signaled.source);
    }
    let source = reported.source.to_string();
    connection_requests::accept(geyser, reported.address, reported.via, Some(&source))
}

impl Accepting {
    /// A player the external signaling service sent.
    fn accept_nethernet(&self, connection: Connection) {
        if admits_nethernet(self.geyser, &self.attempts, &connection) {
            init_session(self.geyser, connection, &self.outcomes);
        } else {
            tokio::spawn(async move { connection.close().await });
        }
    }

    async fn run(mut self, listener: &mut impl Accept) {
        // Also after a panic
        let _listening = Listening { geyser: self.geyser, stopped: self.stopped.clone() };
        loop {
            let accepted = tokio::select! {
                _ = self.stopped.wait_for(|stopped| *stopped) => return,
                accepted = listener.accept() => accepted,
            };
            match accepted {
                Ok(connection) => {
                    if listener.admits(self.geyser, &self.attempts, &connection) {
                        init_session(self.geyser, connection, &self.outcomes);
                    } else {
                        // This takes a moment over NetherNet, and others want to join
                        tokio::spawn(async move { connection.close().await });
                    }
                }
                Err(ConnectionError::Closed) => return,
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
    use std::path::PathBuf;

    use bedrock_protocol_rs::network::external_signaling::fake_provider::{FakeProvider, INSTANCE};
    use tempfile::TempDir;

    use super::*;
    use crate::bootstrap::GeyserBootstrap;
    use crate::network::health;

    struct Folder(PathBuf);
    impl GeyserBootstrap for Folder {
        fn config_folder(&self) -> PathBuf {
            self.0.clone()
        }
    }

    /// Listens on a free port of this machine, with a service that is there for the modes that want it.
    async fn start(mode: &str, port: u16, service: &FakeProvider, folder: &TempDir) -> anyhow::Result<RunningServer> {
        let config: GeyserConfig = serde_yaml::from_str(&format!(
            "bedrock: {{ address: 127.0.0.1, port: {port}, signaling: {{ mode: {mode}, stun-discovery: false, \
             nxs: {{ endpoint: '{}' }} }} }}\n\
             advanced: {{ nxs: {{ connection-checks: false }} }}",
            service.origin
        ))
        .unwrap();
        let geyser = Box::leak(Box::new(Geyser::new(Box::new(Folder(folder.path().to_owned())), config.clone())));
        RunningServer::start(geyser, &config).await
    }

    async fn is_registered(server: &RunningServer) -> bool {
        for _ in 0..1000 {
            let published = server.nethernet().external.published();
            if published.is_some_and(|published| published.instance_id.as_deref() == Some(INSTANCE)) {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        false
    }

    /// Holds a port that built-in signaling needs. Its number is free for the UDP socket of the players.
    fn take_signaling_port() -> std::net::TcpListener {
        loop {
            // One that was free for UDP just now is not given out again right away
            let udp = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
            if let Ok(taken) = std::net::TcpListener::bind(udp.local_addr().unwrap()) {
                return taken;
            }
        }
    }

    #[tokio::test]
    async fn only_uses_the_external_service_in_the_modes_that_name_it() {
        for (mode, builtin) in [("nxs", false), ("hybrid", true)] {
            let (service, folder) = (FakeProvider::start().await, tempfile::tempdir().unwrap());
            let server = start(mode, 0, &service, &folder).await.unwrap();
            assert!(is_registered(&server).await, "{mode}");
            assert_eq!(server.nethernet().builtin.is_some(), builtin, "{mode}");
            server.shutdown().await;
            assert_eq!(service.state().last_heartbeat()["acceptingPlayers"], false, "{mode}");

            // It holds nothing anymore that a reload needs
            let server = start(mode, 0, &service, &folder).await.unwrap();
            assert!(is_registered(&server).await, "{mode}");
            assert_eq!(service.state().registrations, 1, "it is still the same server");
            server.shutdown().await;
        }

        let (service, folder) = (FakeProvider::start().await, tempfile::tempdir().unwrap());
        let server = start("builtin", 0, &service, &folder).await.unwrap();
        // The others were registered by now
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert!(server.nethernet().builtin.is_some() && server.nethernet().external.client().is_none());
        server.shutdown().await;

        // Nor when nobody could join otherwise
        let taken = take_signaling_port();
        let refused = start("builtin", taken.local_addr().unwrap().port(), &service, &folder).await.err().unwrap();
        assert!(refused.to_string().contains("set \"mode\" under \"bedrock.signaling\" to \"nxs\""), "{refused}");
        assert_eq!(service.state().connections, 0);
        assert!(!folder.path().join("nethernet/provider-state").exists());
    }

    #[tokio::test]
    async fn the_service_makes_up_for_built_in_signaling_that_cannot_start() {
        let (service, folder) = (FakeProvider::start().await, tempfile::tempdir().unwrap());
        let taken = take_signaling_port();
        let server = start("hybrid", taken.local_addr().unwrap().port(), &service, &folder).await.unwrap();
        assert!(is_registered(&server).await);
        assert!(server.nethernet().builtin.is_none());
        server.shutdown().await;
    }

    /// Clients, until something breaks
    struct Breaking(Option<ConnectionError>);

    impl Accept for Breaking {
        async fn accept(&mut self) -> Result<Connection, ConnectionError> {
            match self.0.take() {
                Some(error) => Err(error),
                None => std::future::pending().await,
            }
        }

        fn admits(&self, _: &Geyser, _: &AtomicU32, _: &Connection) -> bool {
            panic!("there is nobody")
        }
    }

    struct Panicking;

    impl Accept for Panicking {
        async fn accept(&mut self) -> Result<Connection, ConnectionError> {
            panic!("on purpose")
        }

        fn admits(&self, _: &Geyser, _: &AtomicU32, _: &Connection) -> bool {
            true
        }
    }

    #[derive(Clone, Default)]
    struct Stops(Arc<AtomicU32>);

    impl GeyserBootstrap for Stops {
        fn stop(&self) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }

    #[tokio::test]
    async fn the_program_ends_with_a_listener_that_broke() {
        let start = || {
            let stops = Stops::default();
            let geyser: &Geyser = Box::leak(Box::new(Geyser::new(Box::new(stops.clone()), GeyserConfig::default())));
            let stop = watch::Sender::new(false);
            let accepting = Accepting {
                geyser,
                attempts: Arc::default(),
                outcomes: ExternalSignaling::new(PathBuf::new()).outcomes().clone(),
                stopped: stop.subscribe(),
            };
            (stops.0, geyser, stop, accepting)
        };
        let (stops, geyser, _stop, accepting) = start();
        accepting.run(&mut Breaking(Some(ConnectionError::Closed))).await;
        assert!(geyser.has_lost_a_listener());
        assert_eq!(stops.load(Ordering::Relaxed), 1);

        let (stops, geyser, _stop, accepting) = start();
        tokio::spawn(async move { accepting.run(&mut Panicking).await }).await.unwrap_err();
        assert!(geyser.has_lost_a_listener());
        assert_eq!(stops.load(Ordering::Relaxed), 1);

        // A stop or reload, and a server that did not start
        for asks in [true, false] {
            let (stops, geyser, stop, accepting) = start();
            let listening = tokio::spawn(async move { accepting.run(&mut Breaking(None)).await });
            tokio::task::yield_now().await;
            if asks {
                stop.send_replace(true);
            } else {
                drop(stop);
            }
            listening.await.unwrap();
            assert!(!geyser.has_lost_a_listener());
            assert_eq!(stops.load(Ordering::Relaxed), 0);
        }
    }

    /// Docker ends whoever takes longer than 10 seconds to stop
    #[tokio::test]
    async fn stops_in_time_without_the_external_service() {
        let (service, folder) = (FakeProvider::start().await, tempfile::tempdir().unwrap());
        let server = start("nxs", 0, &service, &folder).await.unwrap();
        assert!(is_registered(&server).await);
        service.state().refuse("heartbeat", u32::MAX, 503, serde_json::json!({}), Some("10"));
        let stopping = Instant::now();
        server.shutdown_for_good().await;
        assert!(stopping.elapsed() < Duration::from_secs(9), "{:?}", stopping.elapsed());
    }

    /// Otherwise the files of the service would still be in use when it starts again
    #[tokio::test]
    async fn a_reload_waits_longer_for_the_external_service() {
        let (service, folder) = (FakeProvider::start().await, tempfile::tempdir().unwrap());
        let server = start("nxs", 0, &service, &folder).await.unwrap();
        assert!(is_registered(&server).await);
        service.state().refuse("heartbeat", 1, 503, serde_json::json!({}), Some("8"));
        server.shutdown().await;
        assert_eq!(service.state().last_heartbeat()["acceptingPlayers"], false);
        let server = start("nxs", 0, &service, &folder).await.unwrap();
        assert!(is_registered(&server).await);
        server.shutdown().await;
    }

    #[tokio::test]
    async fn raknet_alone_is_healthy() {
        let (taken, folder) = (take_signaling_port(), tempfile::tempdir().unwrap());
        std::fs::write(folder.path().join("empty"), "").unwrap();
        let port = taken.local_addr().unwrap().port();
        let webrtc_port = std::net::UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        // Signaling cannot start: its port is taken, or the file with the token is empty
        for signaling in ["mode: builtin", "mode: nxs, nxs: { token: 'file:empty' }"] {
            let config: GeyserConfig = serde_yaml::from_str(&format!(
                "bedrock: {{ address: 127.0.0.1, port: {port}, webrtc-port: {webrtc_port}, transport: both, \
                 signaling: {{ stun-discovery: false, {signaling} }} }}"
            ))
            .unwrap();
            let geyser = Box::leak(Box::new(Geyser::new(Box::new(Folder(folder.path().to_owned())), config.clone())));
            let server = RunningServer::start(geyser, &config).await.unwrap();
            assert!(server.nethernet().builtin.is_none());
            health::announce(folder.path(), server.probe());
            health::check(folder.path()).expect(signaling);
            server.shutdown().await;
            assert!(health::check(folder.path()).is_err(), "{signaling}");
        }
    }

    #[tokio::test]
    async fn knows_what_the_health_check_has_to_ask() {
        let folder = tempfile::tempdir().unwrap();
        let service = FakeProvider::start().await;
        for mode in ["builtin", "nxs", "hybrid"] {
            let server = start(mode, 0, &service, &folder).await.unwrap();
            assert_eq!(matches!(server.probe(), Some(Probe::Udp(_))), mode == "nxs", "{mode}: {:?}", server.probe());
            health::announce(folder.path(), server.probe());
            let checked = tokio::task::spawn_blocking({
                let folder = folder.path().to_owned();
                move || health::check(&folder)
            });
            checked.await.unwrap().unwrap();
            server.shutdown().await;
            assert!(health::check(folder.path()).is_err(), "{mode}");
        }
    }

    #[tokio::test]
    async fn a_certificate_is_healthy_too() {
        let folder = tempfile::tempdir().unwrap();
        let made = rcgen::generate_simple_self_signed(["localhost".to_owned()]).unwrap();
        std::fs::write(folder.path().join("chain.pem"), made.cert.pem()).unwrap();
        std::fs::write(folder.path().join("key.pem"), made.signing_key.serialize_pem()).unwrap();
        let config: GeyserConfig = serde_yaml::from_str(
            "bedrock: { address: 127.0.0.1, port: 0, signaling: { stun-discovery: false, \
             builtin: { https: { certificate: chain.pem, private-key: key.pem } } } }",
        )
        .unwrap();
        let geyser = Box::leak(Box::new(Geyser::new(Box::new(Folder(folder.path().to_owned())), config.clone())));
        let server = RunningServer::start(geyser, &config).await.unwrap();
        assert!(matches!(server.probe(), Some(Probe::Https(_))));
        health::announce(folder.path(), server.probe());
        let checked = tokio::task::spawn_blocking({
            let folder = folder.path().to_owned();
            move || health::check(&folder)
        });
        checked.await.unwrap().unwrap();
        server.shutdown().await;
    }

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
