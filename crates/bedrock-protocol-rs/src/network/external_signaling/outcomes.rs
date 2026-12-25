//! Telling the provider what became of the players it sent.
//!
//! Ported from: org/cloudburstmc/netty/signaling/ProviderClient.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/ProviderClient.java

use std::time::Duration;

use serde_json::{json, Value};
use tokio::sync::mpsc;
use tokio::time::Instant;

use super::client::Provider;
use super::exchange::Call;
use super::failure::Failure;
use super::host::Event;
use super::log::Operation;
use super::registration::{extension, CONNECTIVITY_EXTENSION};
use super::unix_millis;

/// Reports of what the game decided that wait to be collected.
pub(super) const QUEUE: usize = 256;
/// A report waits this long for others, unless there are enough before.
const GATHERING: Duration = Duration::from_secs(10);
const BATCH: usize = 100;
/// Reports kept while the provider takes none.
const MAX_PENDING: usize = 1000;
const TIMEOUT: Duration = Duration::from_secs(3);

/// What the game made of a player the provider sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameOutcome {
    Joined,
    Rejected,
}

impl GameOutcome {
    /// `reason` is a word for programs, never something about the player.
    pub(super) fn report(self, ticket: &str, reason: &str) -> Value {
        let stage = match self {
            Self::Joined => "ticket.game_joined",
            Self::Rejected => "ticket.game_rejected",
        };
        json!({"ticketId": ticket, "stage": stage, "occurredAt": unix_millis(), "reason": reason})
    }
}

pub(super) struct Outcomes {
    game: mpsc::Receiver<Value>,
    /// When to send what is saved.
    due: Option<Instant>,
    /// Not before, after a failure.
    next: Instant,
    failures: u32,
}

impl Outcomes {
    pub fn new(game: mpsc::Receiver<Value>) -> Self {
        Self { game, due: None, next: Instant::now(), failures: 0 }
    }

    /// Drops what was about an earlier registration.
    pub fn forget(&mut self) {
        while self.game.try_recv().is_ok() {}
        self.due = None;
    }
}

impl Provider {
    pub async fn report_outcomes(&mut self) {
        if Instant::now() < self.outcomes.next {
            return;
        }
        if let Err(failure) = self.send_outcomes(false).await {
            self.outcomes.failures += 1;
            self.outcomes.next = Instant::now() + failure.backoff(self.outcomes.failures);
            if !self.relinquished {
                self.log.failed(Operation::Events, &failure.to_string());
            }
        }
    }

    /// Saves new reports right away and sends them together. Returns whether some are left.
    async fn send_outcomes(&mut self, at_once: bool) -> Result<bool, Failure> {
        let mut pending = match self.state.remove("pendingEvents") {
            Some(Value::Array(pending)) => pending,
            _ => Vec::new(),
        };
        let known = pending.len();
        let room = BATCH.min(MAX_PENDING.saturating_sub(known));
        for event in self.host.take_events(room) {
            // The live connection said so about an assisted player already
            if event.stage == Event::FAILED && !event.reason.starts_with("assisted_") {
                self.log.player_connection_failed();
            }
            pending.push(event.to_json());
        }
        while pending.len() < known + room {
            let Ok(report) = self.outcomes.game.try_recv() else { break };
            pending.push(report);
        }
        let count = pending.len();
        let mut batch: Vec<Value> = pending.iter().take(BATCH).cloned().collect();
        self.state.insert("pendingEvents".to_owned(), pending.into());
        if count == 0 {
            self.outcomes.due = None;
            return Ok(false);
        }
        if count > known {
            self.save().await?;
        }
        let now = Instant::now();
        let due = *self.outcomes.due.get_or_insert(now + GATHERING);
        if !at_once && count < BATCH && now < due {
            return Ok(true);
        }

        if extension(&self.discovery, CONNECTIVITY_EXTENSION).is_none() {
            for event in batch.iter_mut().filter_map(Value::as_object_mut) {
                event.remove("remoteAddress");
                event.remove("remotePort");
            }
        }
        let sent = batch.len();
        let call = Call::post("outcomes", &json!({"events": batch})).signed().once_within(TIMEOUT);
        match self.exchange(call).await {
            Ok(_) => {}
            // Such an answer never changes, and must not hold up what comes later
            Err(Failure::Refused(refusal))
                if !self.relinquished && (400..500).contains(&refusal.status) && refusal.status != 429 =>
            {
                self.log.dropped_reports(sent, &refusal.code);
            }
            Err(failure) => return Err(failure),
        }
        if let Some(pending) = self.state.get_mut("pendingEvents").and_then(Value::as_array_mut) {
            pending.drain(..sent);
        }
        self.save().await?;
        self.outcomes.due = None;
        self.outcomes.failures = 0;
        self.log.recovered(Operation::Events);
        Ok(count > sent)
    }

    pub(super) async fn send_all_outcomes(&mut self) -> Result<(), Failure> {
        for _ in 0..MAX_PENDING / BATCH {
            if !self.send_outcomes(true).await? {
                break;
            }
        }
        Ok(())
    }
}
