//! Why something the provider was asked for did not happen, and when to ask again.
//!
//! Ported from: org/cloudburstmc/netty/signaling/ProviderClient.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/ProviderClient.java

use std::fmt;
use std::time::Duration;

use rand::Rng;
use serde_json::Value;

use super::operator;
use super::profile::Stale;

/// The first wait after a failure. Each further one doubles it, up to [`MAX_BACKOFF`].
pub(super) const RETRY: Duration = Duration::from_secs(10);
const MAX_BACKOFF: Duration = Duration::from_secs(120);
/// A provider cannot hold a host back for longer than this at a time.
const MAX_RETRY_AFTER: u64 = 86_400;
const MAX_REASON: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// The provider said no.
    Refused(Refusal),
    /// The endpoints of this host changed while the provider was told about them.
    Moved,
    Other(String),
}

/// The provider's answer to a request it did not carry out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub status: u16,
    /// What went wrong, for programs.
    pub code: String,
    /// The same in the provider's words, for the operator to read.
    pub message: Option<String>,
    /// Where the operator can do something about it.
    pub action_url: Option<String>,
    /// How long the provider asked this host to wait.
    pub retry_after: Option<Duration>,
}

impl Refusal {
    /// Each part counts on its own, so an invalid one is dropped and the code kept.
    pub(super) fn read(status: u16, retry_after: Option<&str>, body: &str) -> Self {
        let error: Value = serde_json::from_str(body).unwrap_or_default();
        let is_code = |code: &&str| {
            (1..=80).contains(&code.len())
                && code.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        };
        // Only the form in seconds means something here
        let retry_after = retry_after
            .map(str::trim)
            .filter(|wait| (1..=18).contains(&wait.len()) && wait.bytes().all(|digit| digit.is_ascii_digit()));
        Self {
            status,
            code: error["code"].as_str().filter(is_code).unwrap_or("request_rejected").to_owned(),
            message: operator::text(&error["message"]),
            action_url: operator::url(&error["actionUrl"]),
            retry_after: retry_after
                .and_then(|wait| wait.parse().ok())
                .map(|wait: u64| Duration::from_secs(wait.min(MAX_RETRY_AFTER))),
        }
    }
}

/// Such as "Add a token. (403 capacity_reached) https://provider.example/tokens"
impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { status, code, .. } = self;
        match &self.message {
            Some(message) => write!(f, "{message} ({status} {code})")?,
            None => write!(f, "Provider request failed: {status} {code}")?,
        }
        match &self.action_url {
            Some(url) => write!(f, " {url}"),
            None => Ok(()),
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(refusal) => refusal.fmt(f),
            Self::Moved => f.write_str("The endpoints of this host changed"),
            Self::Other(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for Failure {}

impl From<String> for Failure {
    fn from(reason: String) -> Self {
        Self::Other(reason)
    }
}

impl From<&str> for Failure {
    fn from(reason: &str) -> Self {
        Self::Other(reason.to_owned())
    }
}

impl From<Stale> for Failure {
    fn from(stale: Stale) -> Self {
        match stale {
            Stale::Changed => Self::Moved,
            Stale::Closed => Self::Other("This host takes no players anymore".to_owned()),
        }
    }
}

impl Failure {
    pub(super) fn has_code(&self, code: &str) -> bool {
        matches!(self, Self::Refused(refusal) if refusal.code == code)
    }

    fn retry_after(&self) -> Option<Duration> {
        match self {
            Self::Refused(refusal) => refusal.retry_after,
            _ => None,
        }
    }

    /// How long to wait after this many failures in a row, plus up to a tenth so that hosts do not
    /// come back all at once.
    pub(super) fn backoff(&self, failures: u32) -> Duration {
        let wait = match self.retry_after() {
            Some(wait) => wait.max(RETRY),
            None => (RETRY * 2u32.pow(failures.clamp(1, 5) - 1)).min(MAX_BACKOFF),
        };
        wait + rand::thread_rng().gen_range(Duration::ZERO..=wait / 10)
    }

    /// How long to wait before registering again, if the provider only refused for now.
    pub(super) fn registration_retry(&self) -> Option<Duration> {
        let for_now = self.has_code("rate_limited") || self.has_code("capacity_reached");
        self.retry_after().filter(|_| for_now).map(|wait| wait.max(RETRY))
    }
}

/// What lies at the bottom of an error, on one line that is not too long.
pub(super) fn reason_of(error: &(dyn std::error::Error + 'static)) -> String {
    let mut cause = error;
    while let Some(next) = cause.source() {
        cause = next;
    }
    let line = cause.to_string().split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= MAX_REASON {
        return line;
    }
    line.chars().take(MAX_REASON - 3).chain("...".chars()).collect()
}

/// Ported from: org/cloudburstmc/netty/signaling/ProviderClientTest.java
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_carries_the_providers_message_link_and_wait() {
        let body = r#"{"code":"capacity_reached","message":"Add a token, or start the server again later.",
            "actionUrl":"https://provider.example/tokens"}"#;
        let refusal = Refusal::read(403, Some(" 3600 "), body);
        assert_eq!(refusal.retry_after, Some(Duration::from_secs(3600)));
        assert_eq!(
            refusal.to_string(),
            "Add a token, or start the server again later. (403 capacity_reached) https://provider.example/tokens"
        );

        // A link never carries credentials, so one that does is not shown
        let body = r#"{"code":"registration_disabled","message":"Registration is closed.",
            "actionUrl":"https://operator:secret@provider.example/tokens"}"#;
        let refusal = Refusal::read(403, None, body);
        assert_eq!((&refusal.action_url, refusal.retry_after), (&None, None));
        assert_eq!(refusal.to_string(), "Registration is closed. (403 registration_disabled)");

        for body in ["", "[]", r#"{"code":"NOT A CODE","message":"two\nlines"}"#, r#"{"code":7}"#] {
            let refusal = Refusal::read(500, Some("Wed, 21 Oct 2026 07:28:00 GMT"), body);
            assert_eq!(refusal.to_string(), "Provider request failed: 500 request_rejected", "{body}");
            assert_eq!(refusal.retry_after, None);
        }
        assert_eq!(Refusal::read(429, Some("999999999"), "").retry_after, Some(Duration::from_secs(86_400)));
    }

    #[test]
    fn waits_longer_the_more_often_something_fails() {
        let within_jitter = |seconds: u64, wait: Duration| {
            let base = Duration::from_secs(seconds);
            assert!(wait >= base && wait <= base + base / 10, "{wait:?} is not {seconds} s plus jitter");
        };
        for (failures, seconds) in (1..).zip([10, 20, 40, 80, 120, 120]) {
            within_jitter(seconds, Failure::Moved.backoff(failures));
        }
        // What the provider asks for replaces that, though it is never below 10 seconds
        let refused = |wait| Failure::Refused(Refusal::read(429, Some(wait), r#"{"code":"rate_limited"}"#));
        within_jitter(60, refused("60").backoff(1));
        within_jitter(10, refused("3").backoff(5));

        assert_eq!(refused("3").registration_retry(), Some(RETRY));
        assert_eq!(Failure::Refused(Refusal::read(429, None, r#"{"code":"rate_limited"}"#)).registration_retry(), None);
        assert_eq!(Failure::Refused(Refusal::read(403, Some("60"), "")).registration_retry(), None);
    }

    #[test]
    fn a_reason_is_one_short_line() {
        let error = |text: String| std::io::Error::other(text);
        assert_eq!(reason_of(&error("certificate\n expired".to_owned())), "certificate expired");
        assert_eq!(reason_of(&error("x".repeat(300))).len(), 200);
    }
}
