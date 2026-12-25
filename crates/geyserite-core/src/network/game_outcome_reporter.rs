//! Tells the external signaling service what the game made of the players it sent. That a player got
//! connected says nothing about it.
//!
//! Ported from: org/geysermc/geyser/network/bedrock/nethernet/signaling/provider/GameOutcomeReporter.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/bedrock/nethernet/signaling/provider/GameOutcomeReporter.java

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use bedrock_protocol_rs::network::external_signaling::GameOutcome;

/// Takes the ticket of a player, what became of them and why. Returns false if that was dropped.
type Sink = Box<dyn Fn(&str, GameOutcome, &str) -> bool + Send + Sync>;

pub(super) struct GameOutcomeReporter {
    sink: Sink,
    dropped: AtomicU64,
}

impl GameOutcomeReporter {
    pub fn new(sink: Sink) -> Self {
        Self { sink, dropped: AtomicU64::new(0) }
    }

    /// How many outcomes the service will never hear of.
    pub fn dropped_events(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    /// The outcome of a player with this ticket, which is still open.
    pub fn player(self: &Arc<Self>, ticket: Arc<str>) -> PlayerOutcome {
        PlayerOutcome { reporter: self.clone(), ticket, reported: AtomicBool::new(false) }
    }
}

/// What becomes of one player. Only the first thing that happens counts.
pub struct PlayerOutcome {
    reporter: Arc<GameOutcomeReporter>,
    ticket: Arc<str>,
    reported: AtomicBool,
}

impl PlayerOutcome {
    /// The player is in the game.
    pub fn joined(&self) {
        self.report(GameOutcome::Joined, "play_ready");
    }

    /// The server sends the player away, which is no rejection if they were in the game before.
    pub fn sent_away(&self, supports_version: bool) {
        self.report(GameOutcome::Rejected, if supports_version { "server_rejected" } else { "unsupported_version" });
    }

    /// Nothing about the player goes out, like their name or the text they see.
    fn report(&self, outcome: GameOutcome, reason: &str) {
        // An outcome that was dropped still counts, or leaving later would look like a rejection
        if !self.reported.swap(true, Ordering::AcqRel) && !(self.reporter.sink)(&self.ticket, outcome, reason) {
            self.reporter.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// Ported from: org/geysermc/geyser/network/bedrock/nethernet/signaling/provider/GameOutcomeReporterTest.java
#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::{DisconnectPacket, RequestNetworkSettingsPacket};
    use parking_lot::Mutex;

    use super::super::login_packet_handler::LoginPacketHandler;
    use super::super::protocol::DEFAULT_BEDROCK_PROTOCOL;
    use super::*;
    use crate::session::GeyserSession;

    type Reports = Arc<Mutex<Vec<(String, GameOutcome, String)>>>;

    fn reporter(accepts: bool) -> (Arc<GameOutcomeReporter>, Reports) {
        let reports = Reports::default();
        let sink = {
            let reports = reports.clone();
            move |ticket: &str, outcome, reason: &str| {
                reports.lock().push((ticket.to_owned(), outcome, reason.to_owned()));
                accepts
            }
        };
        (Arc::new(GameOutcomeReporter::new(Box::new(sink))), reports)
    }

    /// Someone the service sent.
    async fn sent(reporter: &Arc<GameOutcomeReporter>) -> Arc<GeyserSession> {
        let session = GeyserSession::shared_for_test().await;
        session.upstream().write().set_outcome(reporter.player("ticket".into()));
        session
    }

    async fn says_its_version(session: &Arc<GeyserSession>, protocol_version: i32) {
        let packet = RequestNetworkSettingsPacket { protocol_version };
        let mut handler = LoginPacketHandler::new(session.clone());
        handler.handle_request_network_settings(packet).await.unwrap();
    }

    fn reported(outcome: GameOutcome, reason: &str) -> Vec<(String, GameOutcome, String)> {
        vec![("ticket".to_owned(), outcome, reason.to_owned())]
    }

    #[tokio::test]
    async fn an_unsupported_version_is_rejected_once() {
        let (reporter, reports) = reporter(true);
        let session = sent(&reporter).await;
        says_its_version(&session, 101).await;
        session.disconnect("Private text must never reach telemetry");
        assert_eq!(*reports.lock(), reported(GameOutcome::Rejected, "unsupported_version"));
        assert_eq!(session.take_sent::<DisconnectPacket>().len(), 1);
    }

    #[tokio::test]
    async fn only_the_server_rejects_players() {
        let (reporter, reports) = reporter(true);
        let session = sent(&reporter).await;
        says_its_version(&session, DEFAULT_BEDROCK_PROTOCOL).await;
        session.disconnect("Private text must never reach telemetry");
        assert_eq!(*reports.lock(), reported(GameOutcome::Rejected, "server_rejected"));
        reports.lock().clear();

        // This one leaves on their own
        let session = sent(&reporter).await;
        let connection = session.upstream().read().connection();
        connection.close().await;
        session.disconnect("They are gone");
        assert!(reports.lock().is_empty());
    }

    #[tokio::test]
    async fn leaving_the_game_is_no_rejection() {
        let (reporter, reports) = reporter(true);
        let session = sent(&reporter).await;
        session.upstream().read().joined_game();
        session.upstream().read().joined_game();
        session.disconnect("Bye");
        assert_eq!(*reports.lock(), reported(GameOutcome::Joined, "play_ready"));
    }

    #[tokio::test]
    async fn players_without_a_ticket_are_no_concern_of_the_service() {
        let session = GeyserSession::shared_for_test().await;
        session.upstream().read().joined_game();
        session.disconnect("Bye");
        assert_eq!(session.take_sent::<DisconnectPacket>().len(), 1);
    }

    #[tokio::test]
    async fn a_dropped_outcome_counts_once() {
        let (reporter, reports) = reporter(false);
        let session = sent(&reporter).await;
        session.upstream().read().joined_game();
        session.disconnect("Bye");
        assert_eq!(reporter.dropped_events(), 1);
        assert_eq!(*reports.lock(), reported(GameOutcome::Joined, "play_ready"), "a join is no rejection later");
    }
}
