//! What an operator reads about the exchange with a provider.
//!
//! Ported from: org/cloudburstmc/netty/signaling/ProviderLog.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/ProviderLog.java

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use tokio::time::Instant;
use tracing::Level;

/// Takes each message, which never holds a secret.
pub type LogSink = Arc<dyn Fn(Level, String) + Send + Sync>;

/// A failure that lasts this long warns again, so a long outage is not one line in an old log.
const REMINDER: Duration = Duration::from_secs(30 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Operation {
    Status,
    Events,
    ServerStatus,
    Connectivity,
    WebSocket,
    Storage,
    Drain,
    Deregister,
}

impl Operation {
    /// What failed, what happens next, and what to say once it works again.
    fn texts(self) -> [&'static str; 3] {
        match self {
            Self::Status => [
                "Cannot update the signaling service",
                " Retrying automatically.",
                "Signaling service updates have resumed.",
            ],
            Self::Events => [
                "Cannot send connection reports",
                " Retrying automatically.",
                "Connection reports are being sent again.",
            ],
            Self::ServerStatus => {
                ["Cannot read the server status", " Retrying automatically.", "Server status is available again."]
            }
            Self::Connectivity => [
                "Cannot read connection check results",
                " Retrying automatically.",
                "Connection check results are available again.",
            ],
            Self::WebSocket => [
                "Lost the live connection to the signaling service",
                " Reconnecting automatically.",
                "Reconnected to the signaling service.",
            ],
            Self::Storage => {
                ["Cannot save signaling settings", " Signaling is stopping.", "Signaling settings can be saved again."]
            }
            Self::Drain => ["Could not tell the signaling service that the server is stopping", "", ""],
            Self::Deregister => {
                ["Could not remove this server from the signaling service", " It expires there instead.", ""]
            }
        }
    }

    /// Such as "Cannot update the signaling service: connection refused. Retrying automatically."
    fn message(self, reason: &str) -> String {
        let [failure, outcome, _] = self.texts();
        format!("{failure}: {reason}.{outcome}")
    }
}

struct Streak {
    started: Instant,
    warned: Instant,
}

/// Follows the failures of each operation on its own, so that they only warn when they start.
pub(super) struct ProviderLog {
    sink: LogSink,
    failing: HashMap<Operation, Streak>,
}

impl ProviderLog {
    pub fn new(sink: LogSink) -> Self {
        Self { sink, failing: HashMap::new() }
    }

    /// Warns about the first failure in a row, and again every [`REMINDER`].
    pub fn failed(&mut self, operation: Operation, reason: &str) {
        let now = Instant::now();
        let message = operation.message(reason);
        match self.failing.get_mut(&operation) {
            None => {
                self.failing.insert(operation, Streak { started: now, warned: now });
                (self.sink)(Level::WARN, message);
            }
            Some(streak) if now - streak.warned >= REMINDER => {
                streak.warned = now;
                let minutes = (now - streak.started).as_secs() / 60;
                (self.sink)(Level::WARN, format!("{message} Failing for {minutes} minutes."));
            }
            Some(_) => (self.sink)(Level::DEBUG, message),
        }
    }

    pub fn recovered(&mut self, operation: Operation) {
        if self.failing.remove(&operation).is_some() {
            (self.sink)(Level::INFO, operation.texts()[2].to_owned());
        }
    }

    /// Each failed player matters, even when another one just failed too.
    pub fn assisted_join_failed(&self, diagnostic: bool) {
        if diagnostic {
            (self.sink)(Level::DEBUG, "An assisted connection check could not complete.".to_owned());
        } else {
            self.warn("A player could not connect using an assisted join.".to_owned());
        }
    }

    pub fn player_connection_failed(&self) {
        self.warn("A player could not connect to the server.".to_owned());
    }

    pub fn registration_lost(&self, instance: &str) {
        self.warn(format!(
            "The signaling service no longer knows server {instance}. Registering it again as a new server."
        ));
    }

    pub fn registration_deferred(&self, reason: &str, wait: Duration) {
        self.warn(format!(
            "The signaling service cannot register this server yet: {reason}. Trying again in {}.",
            described(wait)
        ));
    }

    /// `offset` is how many milliseconds the provider's clock is ahead.
    pub fn clock_skew(&self, offset: i64) {
        self.warn(format!(
            "This machine's clock is {}{} the signaling service, which refuses requests signed too far from its own \
             time. Set the clock right, with NTP where possible.",
            described(Duration::from_millis(offset.unsigned_abs())),
            if offset > 0 { " behind" } else { " ahead of" }
        ));
    }

    pub fn clock_in_step(&self) {
        let message = "This machine's clock is in step with the signaling service again.";
        (self.sink)(Level::INFO, message.to_owned());
    }

    pub fn registration_gone(&self, reason: &str) {
        self.warn(format!(
            "The signaling service no longer has this server's registration: {reason}. Signaling is stopping until the \
             server restarts."
        ));
    }

    pub fn replaced(&self) {
        self.warn("Another process took over this server's signaling registration. Signaling is stopping.".to_owned());
    }

    pub fn dropped_reports(&self, count: usize, code: &str) {
        (self.sink)(Level::DEBUG, format!("Dropped {count} rejected reports: {code}"));
    }

    fn warn(&self, message: String) {
        (self.sink)(Level::WARN, message);
    }
}

/// Such as "45 seconds", "20 minutes" or "3 hours".
pub(super) fn described(wait: Duration) -> String {
    match wait.as_secs() {
        seconds @ ..120 => format!("{seconds} seconds"),
        seconds @ 120..7200 => format!("{} minutes", (seconds + 30) / 60),
        seconds => format!("{} hours", (seconds + 1800) / 3600),
    }
}

/// Ported from: org/cloudburstmc/netty/signaling/ProviderLogTest.java
#[cfg(test)]
mod tests {
    use super::super::testing::Logged;
    use super::Operation::*;
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn retries_stay_quiet_until_the_same_operation_recovers() {
        let logged = Logged::default();
        let mut log = ProviderLog::new(logged.sink());
        log.recovered(Status);
        log.failed(Status, "refused");
        log.failed(Status, "refused");
        log.failed(WebSocket, "refused");
        log.recovered(Status);
        log.recovered(Status);
        log.failed(WebSocket, "refused");
        log.recovered(WebSocket);
        log.failed(Status, "refused");
        let status = "Cannot update the signaling service: refused. Retrying automatically.";
        let websocket = "Lost the live connection to the signaling service: refused. Reconnecting automatically.";
        let expected = [
            (Level::WARN, status),
            (Level::DEBUG, status),
            (Level::WARN, websocket),
            (Level::INFO, "Signaling service updates have resumed."),
            (Level::DEBUG, websocket),
            (Level::INFO, "Reconnected to the signaling service."),
            (Level::WARN, status),
        ];
        assert_eq!(logged.take(), expected.map(|(level, message)| (level, message.to_owned())));
    }

    #[tokio::test(start_paused = true)]
    async fn a_long_failure_warns_again_every_half_hour() {
        let logged = Logged::default();
        let mut log = ProviderLog::new(logged.sink());
        log.failed(Drain, "refused");
        tokio::time::advance(REMINDER.saturating_sub(Duration::from_nanos(1))).await;
        log.failed(Drain, "refused");
        tokio::time::advance(Duration::from_secs(5 * 60)).await;
        log.failed(Drain, "refused");
        log.failed(Drain, "refused");
        let messages = logged.take();
        let levels: Vec<Level> = messages.iter().map(|(level, _)| *level).collect();
        assert_eq!(levels, [Level::WARN, Level::DEBUG, Level::WARN, Level::DEBUG]);
        assert_eq!(
            messages[2].1,
            "Could not tell the signaling service that the server is stopping: refused. Failing for 34 minutes."
        );
    }

    #[test]
    fn a_wait_is_told_in_the_unit_that_fits() {
        for (seconds, text) in
            [(45, "45 seconds"), (119, "119 seconds"), (1190, "20 minutes"), (7199, "120 minutes"), (10_000, "3 hours")]
        {
            assert_eq!(described(Duration::from_secs(seconds)), text);
        }
    }

    #[test]
    fn says_which_way_the_clock_is_off() {
        let logged = Logged::default();
        let log = ProviderLog::new(logged.sink());
        log.clock_skew(45_000);
        log.clock_skew(-600_000);
        let messages = logged.take();
        assert!(messages[0].1.starts_with("This machine's clock is 45 seconds behind the signaling service,"));
        assert!(messages[1].1.starts_with("This machine's clock is 10 minutes ahead of the signaling service,"));
    }
}
