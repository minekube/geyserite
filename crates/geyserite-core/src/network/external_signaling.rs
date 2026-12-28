//! The external signaling service as this server uses it. Only a config that asks for the service
//! ever makes this contact it.
//!
//! Ported from: org/geysermc/geyser/network/bedrock/nethernet/NetherNetServer.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/bedrock/nethernet/NetherNetServer.java
//!
//! Ported from: org/geysermc/geyser/network/bedrock/nethernet/signaling/provider/GeyserStatusCollector.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/bedrock/nethernet/signaling/provider/GeyserStatusCollector.java

use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, bail, Context};
use bedrock_protocol_rs::network::external_signaling::{
    BedrockProtocols, Client, ListedStatus, Location, LogSink, Observation, OperatorAction, PublishedEndpoints,
    Registration, Settings, Software,
};
use bedrock_protocol_rs::network::nethernet::WebRtcPort;
use bedrock_protocol_rs::network::Connection;
use chrono::{DateTime, SecondsFormat};
use parking_lot::Mutex;
use tracing::{debug, error, info, warn, Level};

use super::game_outcome_reporter::GameOutcomeReporter;
use super::protocol::{DEFAULT_BEDROCK_VERSION, SUPPORTED_PROTOCOLS};
use super::{bedrock_ping_handler, secret_value};
use crate::config::GeyserConfig;
use crate::constants::NAME;
use crate::geyser::Geyser;
use crate::util::build_data;

/// How long the service has to take note that this server is gone.
const SHUTDOWN_WAIT: Duration = Duration::from_secs(20);

pub struct ExternalSignaling {
    /// Where NetherNet keeps its files.
    folder: PathBuf,
    /// While it runs.
    running: Arc<Mutex<Option<Running>>>,
    /// Shown in server lists instead of what a ping would answer.
    forced_status: Arc<Mutex<Option<ListedStatus>>>,
    outcomes: Arc<GameOutcomeReporter>,
}

struct Running {
    client: Arc<Client>,
    /// Once it is registered.
    instance_id: Option<String>,
}

/// What the service hands joining players.
pub struct Published {
    /// `None` while it confirmed nothing.
    pub endpoints: Option<PublishedEndpoints>,
    /// The id the service knows this server by, once it does.
    pub instance_id: Option<String>,
    /// How far the clock of the service is ahead of this machine's.
    pub clock_offset_millis: i64,
}

impl ExternalSignaling {
    pub(crate) fn new(folder: PathBuf) -> Self {
        let running: Arc<Mutex<Option<Running>>> = Arc::default();
        let outcomes = GameOutcomeReporter::new(Box::new({
            let running = running.clone();
            move |ticket, outcome, reason| {
                let running = running.lock();
                running.as_ref().is_some_and(|running| running.client.report_game_outcome(ticket, outcome, reason))
            }
        }));
        Self { folder, running, forced_status: Arc::default(), outcomes: Arc::new(outcomes) }
    }

    pub(super) fn outcomes(&self) -> &Arc<GameOutcomeReporter> {
        &self.outcomes
    }

    /// How many outcomes of players the service will never hear of.
    pub fn dropped_outcomes(&self) -> u64 {
        self.outcomes.dropped_events()
    }

    /// Talks to the service, if it runs.
    pub fn client(&self) -> Option<Arc<Client>> {
        self.running.lock().as_ref().map(|running| running.client.clone())
    }

    pub fn published(&self) -> Option<Published> {
        self.running.lock().as_ref().map(|running| Published {
            endpoints: running.client.published(),
            instance_id: running.instance_id.clone(),
            clock_offset_millis: running.client.clock_offset(),
        })
    }

    /// Tells the service about the players soon, instead of when it is due.
    pub fn players_changed(&self) {
        if let Some(running) = &*self.running.lock() {
            running.client.status_may_have_changed();
        }
    }

    /// What server lists show.
    pub fn status(&self, geyser: &Geyser) -> Result<ListedStatus, String> {
        self.forced_status().map_or_else(|| listed_status(geyser), Ok)
    }

    pub fn forced_status(&self) -> Option<ListedStatus> {
        self.forced_status.lock().clone()
    }

    /// Shows this in server lists from now on, or what a ping would answer again.
    pub fn force_status(&self, status: Option<ListedStatus>) {
        *self.forced_status.lock() = status;
        self.players_changed();
    }

    /// Registers with the service, whose players arrive on `port`. Runs until `stop` is done, or until the
    /// service doesn't want this server.
    pub(super) async fn run(
        &self,
        port: Arc<WebRtcPort>,
        settings: Settings,
        observe: impl Fn() -> Observation + Send + Sync + 'static,
        accept: impl Fn(Connection),
        stop: impl Future<Output = ()>,
    ) {
        tokio::pin!(stop);
        let service = settings.endpoint.clone();
        let observe = Arc::new({
            let forced = self.forced_status.clone();
            move || {
                let observed = observe();
                Observation { status: forced.lock().clone().map_or(observed.status, Ok), ..observed }
            }
        });
        let state = self.folder.join("provider-state");
        let opened = tokio::select! {
            () = &mut stop => return,
            opened = Client::open(port, &state, settings, observe, log_sink()) => opened,
        };
        let (client, mut registering, mut players) = match opened {
            Ok((client, registering, players)) => (Arc::new(client), registering, players),
            Err(error) => return error!("Could not start the external signaling service: {error}"),
        };
        *self.running.lock() = Some(Running { client: client.clone(), instance_id: None });

        let mut is_registering = true;
        loop {
            tokio::select! {
                () = &mut stop => break,
                Some(player) = players.recv() => accept(player),
                registered = &mut registering, if is_registering => {
                    is_registering = false;
                    match registered {
                        Ok(Ok(registration)) => self.registered(registration, &client, &service),
                        Ok(Err(failure)) => {
                            error!("Could not register with the external signaling service: {failure}");
                            break;
                        }
                        // The client stopped by itself and said why
                        Err(_) => break,
                    }
                }
            }
        }
        *self.running.lock() = None;
        if tokio::time::timeout(SHUTDOWN_WAIT, client.stop()).await.is_err() {
            warn!(
                "The external signaling service has not stopped after {} seconds, so it may not start again.",
                SHUTDOWN_WAIT.as_secs()
            );
        }
    }

    fn registered(&self, registration: Registration, client: &Arc<Client>, service: &str) {
        info!("{}", registration_message(&registration));
        // Says where logins are vouched for, without putting credentials in the log
        debug!("Player logins over NetherNet are verified by the external signaling service at {service}.");
        if let Some(running) = &mut *self.running.lock() {
            running.instance_id = Some(registration.instance_id);
        }
        // The service may offer the operator a link, such as one to claim this server
        let (client, file) = (client.clone(), self.link_file());
        tokio::spawn(async move {
            match client.operator_action().await.map(|action| store_operator_action(&file, action.as_ref())) {
                Ok(Ok(Some(message))) => info!("{message}"),
                Ok(Ok(None)) => {}
                Ok(Err(error)) => {
                    warn!("Could not keep the signaling service's link in {}: {error}", file.display());
                }
                Err(failure) => debug!("Could not ask the signaling service for a link: {failure}"),
            }
        });
    }

    fn link_file(&self) -> PathBuf {
        self.folder.join("operator-link.txt")
    }

    /// Keeps the service's link for the operator in a file, see [`store_operator_action`].
    pub fn store_operator_action(&self, action: Option<&OperatorAction>) -> io::Result<Option<String>> {
        store_operator_action(&self.link_file(), action)
    }
}

/// What a ping of this server answers, as server lists of the service show it.
fn listed_status(geyser: &Geyser) -> Result<ListedStatus, String> {
    let pong = bedrock_ping_handler::on_query(geyser, SocketAddr::from(([127, 0, 0, 1], 0)));
    ListedStatus::new(pong.motd, pong.sub_motd, pong.max_players, 0)
}

/// How this server is doing.
pub(super) fn observe(geyser: &Geyser) -> Observation {
    Observation { status: listed_status(geyser), players: geyser.session_manager().size() as u32 }
}

/// What to register with. `capacity` is how many players fit on this server.
pub(super) fn settings(
    config: &GeyserConfig,
    config_folder: &Path,
    advertised_addresses: Vec<String>,
    capacity: u32,
) -> anyhow::Result<Settings> {
    let signaling = &config.bedrock.signaling;
    let advanced = &config.advanced.nxs;
    let location = Location::read(&advanced.location).map_err(|_| {
        anyhow!(
            "advanced.nxs.location needs a two-letter country code, a latitude and longitude pair, or both; city is \
             optional"
        )
    })?;
    let token = secret_value::resolve(&signaling.nxs.token, config_folder)
        .context("nxs.token file must be readable and contain at most 16384 bytes")?;
    // An empty file is a mistake, and no wish to register without an account
    if token.trim().is_empty() && !signaling.nxs.token.trim().is_empty() {
        bail!("nxs.token must contain one non-empty bearer token");
    }
    let accepted = SUPPORTED_PROTOCOLS.iter().map(|supported| supported.protocol).collect();
    Ok(Settings {
        endpoint: signaling.nxs.endpoint.clone(),
        token,
        // The service names the server after its machine
        label: String::new(),
        advertised_addresses,
        connection_checks: advanced.connection_checks,
        stun_discovery: signaling.stun_discovery,
        assisted_joins: advanced.assisted_joins,
        deregister_on_shutdown: advanced.deregister_on_shutdown,
        location,
        bedrock_protocols: BedrockProtocols::new(accepted, DEFAULT_BEDROCK_VERSION.to_owned())
            .map_err(anyhow::Error::msg)?,
        software: Software { name: NAME.to_owned(), version: build_data::VERSION.to_owned() },
        capacity,
    })
}

fn log_sink() -> LogSink {
    Arc::new(|level, message| match level {
        Level::ERROR => error!("NXS: {message}"),
        Level::WARN => warn!("NXS: {message}"),
        Level::INFO => info!("NXS: {message}"),
        _ => debug!("NXS: {message}"),
    })
}

fn registration_message(registration: &Registration) -> String {
    let id = &registration.instance_id;
    match &registration.public_address {
        Some(address) => {
            format!("Registered with the external signaling service. Players can join at {address} (instance {id}).")
        }
        None => format!(
            "Registered with the external signaling service (instance {id}). The addresses players join with are \
             managed by the service."
        ),
    }
}

/// Writes the link to a file only this user can read, as it grants access to this server and a console is
/// often logged. Without a link the file goes. Returns what the service says and where its link is.
fn store_operator_action(file: &Path, action: Option<&OperatorAction>) -> io::Result<Option<String>> {
    match std::fs::remove_file(file) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let Some(OperatorAction { url, text, expires_at }) = action else { return Ok(None) };
    let expires = i64::try_from(*expires_at).ok().and_then(DateTime::from_timestamp_millis);
    let expires = expires.map(|at| at.to_rfc3339_opts(SecondsFormat::AutoSi, true)).unwrap_or_default();
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    #[cfg(windows)]
    let mut opened = geyserite_windows::files::open_private(&mut options, file)?;
    #[cfg(not(windows))]
    let mut opened = options.open(file)?;
    io::Write::write_all(&mut opened, format!("{text}\n{url}\nExpires {expires}\n").as_bytes())?;
    Ok(Some(format!("{text} The link is in {}.", file.display())))
}

#[cfg(test)]
#[path = "external_signaling_tests.rs"]
mod tests;
