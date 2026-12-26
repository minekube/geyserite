//! What the telemetry knows about one session
//!
//! No Java counterpart.
//!
//! Without telemetry this is when the session started, why it ended and an empty pointer.

use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use bedrock_protocol_rs::network::{Connection, DisconnectReason};

use super::counts::{Counts, GameCounts};
use super::otlp::Label;
use super::{unix_now, Telemetry};
use crate::network::nethernet_connection_stats::bytes;
use crate::network::protocol::{get_protocol, version_string};
use crate::session::GeyserSession;

/// Why a session ended. The texts that players see can have anything in them, so they are never exported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub(crate) enum EndReason {
    /// Nothing else fits
    Other = 1,
    ClientLeft,
    ClientTimedOut,
    ClientTooSlow,
    /// The client sent something that it must not send, or reported an error itself
    ClientError,
    LoginTimedOut,
    UnsupportedVersion,
    InvalidAccount,
    AlreadyLoggedIn,
    ResourcePacks,
    /// The player didn't want to log in to their Java account, or to accept the rules of the server
    LoginDeclined,
    AuthenticationFailed,
    /// The server asks for another way to log in than the config says
    AuthenticationMismatch,
    /// Nobody answers at the address of the server
    ServerUnreachable,
    KickedByServer,
    ServerClosed,
    ServerTimedOut,
    /// The server sent something that can't be read
    ServerError,
    Transferred,
    Extension,
    Shutdown,
    InternalError,
}

impl EndReason {
    const ALL: [Self; 22] = [
        Self::Other,
        Self::ClientLeft,
        Self::ClientTimedOut,
        Self::ClientTooSlow,
        Self::ClientError,
        Self::LoginTimedOut,
        Self::UnsupportedVersion,
        Self::InvalidAccount,
        Self::AlreadyLoggedIn,
        Self::ResourcePacks,
        Self::LoginDeclined,
        Self::AuthenticationFailed,
        Self::AuthenticationMismatch,
        Self::ServerUnreachable,
        Self::KickedByServer,
        Self::ServerClosed,
        Self::ServerTimedOut,
        Self::ServerError,
        Self::Transferred,
        Self::Extension,
        Self::Shutdown,
        Self::InternalError,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Other => "other",
            Self::ClientLeft => "client_left",
            Self::ClientTimedOut => "client_timed_out",
            Self::ClientTooSlow => "client_too_slow",
            Self::ClientError => "client_error",
            Self::LoginTimedOut => "login_timed_out",
            Self::UnsupportedVersion => "unsupported_version",
            Self::InvalidAccount => "invalid_account",
            Self::AlreadyLoggedIn => "already_logged_in",
            Self::ResourcePacks => "resource_packs",
            Self::LoginDeclined => "login_declined",
            Self::AuthenticationFailed => "authentication_failed",
            Self::AuthenticationMismatch => "authentication_mismatch",
            Self::ServerUnreachable => "server_unreachable",
            Self::KickedByServer => "kicked_by_server",
            Self::ServerClosed => "server_closed",
            Self::ServerTimedOut => "server_timed_out",
            Self::ServerError => "server_error",
            Self::Transferred => "transferred",
            Self::Extension => "extension",
            Self::Shutdown => "shutdown",
            Self::InternalError => "internal_error",
        }
    }

    fn from_number(number: u8) -> Self {
        Self::ALL.into_iter().find(|reason| *reason as u8 == number).unwrap_or(Self::Other)
    }

    /// Why the client is gone, if this side didn't end the session
    pub fn of_connection(reason: Option<DisconnectReason>) -> Self {
        match reason {
            None | Some(DisconnectReason::ClosedByRemotePeer) => Self::ClientLeft,
            Some(DisconnectReason::ConnectionLost | DisconnectReason::TimedOut) => Self::ClientTimedOut,
            Some(DisconnectReason::QueueTooLong) => Self::ClientTooSlow,
            Some(
                DisconnectReason::BadPacket
                | DisconnectReason::SplitQueueTooLong
                | DisconnectReason::OrderingQueueTooLong,
            ) => Self::ClientError,
            Some(_) => Self::Other,
        }
    }
}

/// The steps of a login, one after the other. Each is what ends then.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum LoginStep {
    /// Up to when the client has proven who it is
    BedrockHandshake,
    ResourcePacks,
    /// With a Java account this waits for the player
    Authentication,
    JavaConnect,
    JavaLogin,
    Configuration,
    FirstChunk,
    /// The client shows the world
    ClientReady,
}

impl LoginStep {
    pub const ALL: [Self; 8] = [
        Self::BedrockHandshake,
        Self::ResourcePacks,
        Self::Authentication,
        Self::JavaConnect,
        Self::JavaLogin,
        Self::Configuration,
        Self::FirstChunk,
        Self::ClientReady,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::BedrockHandshake => "bedrock_handshake",
            Self::ResourcePacks => "resource_packs",
            Self::Authentication => "authentication",
            Self::JavaConnect => "java_connect",
            Self::JavaLogin => "java_login",
            Self::Configuration => "configuration",
            Self::FirstChunk => "first_chunk",
            Self::ClientReady => "client_ready",
        }
    }
}

/// What players use. Only names that are known here, as the client could claim to be anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Client {
    pub version: &'static str,
    pub platform: &'static str,
    pub transport: &'static str,
}

impl Client {
    pub fn of(session: &GeyserSession) -> Self {
        let protocol = session.protocol_version();
        let claimed = session.bedrock_game_version();
        // The client writes "1.26.71" for 26.71
        let claimed = claimed.strip_prefix("1.").unwrap_or(&claimed);
        let known = get_protocol(protocol).map_or(&[][..], |protocol| protocol.minecraft_versions);
        let version = known.iter().find(|version| **version == claimed).copied();
        let is_raknet = session.upstream().read().connection().uses_bedrock_encryption();
        Self {
            version: version.or_else(|| version_string(protocol)).unwrap_or("unknown"),
            platform: session.device_os().display_name(),
            transport: if is_raknet { "raknet" } else { "nethernet" },
        }
    }

    pub fn labels(self) -> [Label; 3] {
        [
            ("geyserite.client.version", self.version),
            ("geyserite.client.platform", self.platform),
            ("geyserite.client.transport", self.transport),
        ]
    }
}

pub(crate) struct SessionTelemetry {
    started: Instant,
    /// The first [`EndReason`], or 0
    reason: AtomicU8,
    watched: OnceLock<Box<Watched>>,
}

/// Only if there is telemetry
pub(super) struct Watched {
    pub telemetry: Arc<Telemetry>,
    /// In nanoseconds since 1970
    pub started_at: u64,
    /// Connects the login and the end of the session
    pub trace: [u8; 16],
    /// The milliseconds after the start at which each step was over, and 1. Or 0.
    steps: [AtomicU32; LoginStep::ALL.len()],
    has_joined: AtomicBool,
    chunks: AtomicU64,
    known_chunks: AtomicU64,
    switches: AtomicU32,
}

impl Default for SessionTelemetry {
    fn default() -> Self {
        Self { started: Instant::now(), reason: AtomicU8::new(0), watched: OnceLock::new() }
    }
}

impl SessionTelemetry {
    /// From now on the session counts
    pub(super) fn watch(&self, telemetry: Arc<Telemetry>) {
        self.watched.get_or_init(|| {
            Box::new(Watched {
                telemetry,
                started_at: unix_now(),
                trace: rand::random(),
                steps: Default::default(),
                has_joined: AtomicBool::new(false),
                chunks: AtomicU64::new(0),
                known_chunks: AtomicU64::new(0),
                switches: AtomicU32::new(0),
            })
        });
    }

    pub(super) fn watched(&self) -> Option<&Watched> {
        self.watched.get().map(|watched| &**watched)
    }

    pub(super) fn length(&self) -> Duration {
        self.started.elapsed()
    }

    /// Remembers why the session ends. Only the first reason counts, as it causes the others.
    pub(crate) fn ends_because(&self, reason: EndReason) {
        let _ = self.reason.compare_exchange(0, reason as u8, Ordering::Relaxed, Ordering::Relaxed);
    }

    pub(super) fn reason(&self) -> EndReason {
        EndReason::from_number(self.reason.load(Ordering::Relaxed))
    }

    /// A step of the login is over
    pub(crate) fn reached(&self, step: LoginStep) {
        if let Some(watched) = self.watched() {
            let milliseconds = u32::try_from(self.length().as_millis()).unwrap_or(u32::MAX - 1);
            let step = &watched.steps[step as usize];
            let _ = step.compare_exchange(0, milliseconds + 1, Ordering::Relaxed, Ordering::Relaxed);
        }
    }

    /// A Java server has let the player into its game. A proxy does that again for each server.
    pub(crate) fn joined_server(&self) {
        let Some(watched) = self.watched() else { return };
        if watched.has_reached(LoginStep::Configuration) {
            watched.switches.fetch_add(1, Ordering::Relaxed);
        } else {
            self.reached(LoginStep::Configuration);
        }
    }

    /// A chunk doesn't have to be translated, as somebody else got it before
    pub(crate) fn knew_chunk(&self) {
        if let Some(watched) = self.watched() {
            watched.known_chunks.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// A chunk is on its way to the client
    pub(crate) fn sent_chunk(&self, session: &GeyserSession) {
        let Some(watched) = self.watched() else { return };
        watched.chunks.fetch_add(1, Ordering::Relaxed);
        if !watched.has_reached(LoginStep::FirstChunk) {
            self.reached(LoginStep::FirstChunk);
            self.join_if_ready(session);
        }
    }

    /// To be called when the client shows the world. With a Java account that happens before the player logs in to it,
    /// and there are no chunks yet.
    pub(crate) fn join_if_ready(&self, session: &GeyserSession) {
        let Some(watched) = self.watched() else { return };
        let is_ready = watched.has_reached(LoginStep::FirstChunk) && session.is_upstream_initialized();
        if is_ready && !watched.has_joined.swap(true, Ordering::Relaxed) {
            self.reached(LoginStep::ClientReady);
            watched.telemetry.joined(session, watched);
        }
    }

    pub(crate) fn ticked(&self, duration: Duration) {
        if let Some(watched) = self.watched() {
            watched.telemetry.ticks.add(duration);
        }
    }

    /// Measures until it is dropped how long it takes to translate a packet
    pub(crate) fn translates(&self) -> Option<impl Drop + '_> {
        struct Translation<'a>(&'a Watched, Instant);
        impl Drop for Translation<'_> {
            fn drop(&mut self) {
                self.0.telemetry.translations.add(self.1.elapsed());
            }
        }
        self.watched().map(|watched| Translation(watched, Instant::now()))
    }

    /// What the player used so far, for the log
    pub(crate) fn usage(&self, session: &GeyserSession) -> impl fmt::Display {
        let connection = session.upstream().read().connection();
        let server = session.downstream().read().clone();
        let (bedrock, seconds) = (connection.traffic(), self.length().as_secs());
        let mut usage = format!(
            "after {}:{:02}:{:02}, Bedrock: {} sent, {} received",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60,
            bytes(bedrock.sent.read().bytes),
            bytes(bedrock.received.read().bytes)
        );
        if let Some(java) = server.as_ref().map(|server| server.traffic()) {
            usage += &format!(
                ", Java: {} sent, {} received",
                bytes(java.sent.read().bytes),
                bytes(java.received.read().bytes)
            );
        }
        usage
    }

    /// Everything that was counted so far
    pub(super) fn counts(&self, session: &GeyserSession, connection: &Connection) -> Counts {
        let game = self.watched().map(|watched| GameCounts {
            chunks: watched.chunks.load(Ordering::Relaxed),
            known_chunks: watched.known_chunks.load(Ordering::Relaxed),
            switches: watched.switches.load(Ordering::Relaxed).into(),
        });
        let server = session.downstream().read().clone();
        Counts::read(connection, server.as_ref(), game.unwrap_or_default())
    }
}

/// Which steps of a login are over, and when, in milliseconds after the session began
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Steps([u32; LoginStep::ALL.len()]);

impl Steps {
    fn end(&self, step: LoginStep) -> Option<u32> {
        self.0[step as usize].checked_sub(1)
    }

    /// When each step that is over began and ended
    pub fn done(&self) -> impl Iterator<Item = (LoginStep, u32, u32)> + '_ {
        let mut start = 0;
        LoginStep::ALL.into_iter().filter_map(move |step| {
            let end = self.end(step)?.max(start);
            Some((step, std::mem::replace(&mut start, end), end))
        })
    }

    /// The step the login is in, or the last one
    pub fn current(&self) -> LoginStep {
        LoginStep::ALL.into_iter().find(|step| self.end(*step).is_none()).unwrap_or(LoginStep::ClientReady)
    }
}

impl Watched {
    fn has_reached(&self, step: LoginStep) -> bool {
        self.steps[step as usize].load(Ordering::Relaxed) != 0
    }

    pub fn steps(&self) -> Steps {
        Steps(self.steps.each_ref().map(|step| step.load(Ordering::Relaxed)))
    }

    pub fn has_joined(&self) -> bool {
        self.has_joined.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_reason_has_a_number_and_a_name() {
        let mut names: Vec<_> = EndReason::ALL.map(EndReason::name).into();
        for reason in EndReason::ALL {
            assert_eq!(EndReason::from_number(reason as u8), reason);
        }
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), EndReason::ALL.len());
        assert_eq!(EndReason::from_number(0), EndReason::Other);
    }

    #[test]
    fn a_session_without_telemetry_only_knows_its_end() {
        let telemetry = SessionTelemetry::default();
        telemetry.reached(LoginStep::BedrockHandshake);
        assert!(telemetry.watched().is_none() && telemetry.translates().is_none());
        telemetry.ends_because(EndReason::ServerClosed);
        telemetry.ends_because(EndReason::ClientLeft);
        assert_eq!(telemetry.reason(), EndReason::ServerClosed);
        // The start, a pointer with its lock, and the reason
        assert!(std::mem::size_of::<SessionTelemetry>() <= 48);
    }
}
