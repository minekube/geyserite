//! What a provider has to say to the operator of this host.
//!
//! Ported from: org/cloudburstmc/netty/signaling/ProviderClient.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/ProviderClient.java

use std::fmt;

use reqwest::Url;
use serde_json::Value;

use super::contract::whole;

/// A link the provider offers the operator, such as one to claim this server. Whoever has it can
/// use it, so it does not belong into a log.
#[derive(Clone, PartialEq, Eq)]
pub struct OperatorAction {
    pub url: String,
    pub text: String,
    /// In milliseconds since 1970.
    pub expires_at: u64,
}

impl OperatorAction {
    /// `None` for one that is not valid, as whatever carried it still counts.
    pub(super) fn read(value: &Value) -> Option<Self> {
        Some(Self {
            url: url(&value["url"])?,
            text: text(&value["text"])?,
            expires_at: whole(value, "expiresAt").ok()?,
        })
    }
}

impl fmt::Debug for OperatorAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "OperatorAction(expires_at: {})", self.expires_at)
    }
}

pub(super) fn text(value: &Value) -> Option<String> {
    let text = value.as_str()?;
    let readable = (1..=256).contains(&text.chars().count()) && !text.contains(char::is_control);
    readable.then(|| text.to_owned())
}

/// A link that is safe to show: to a web page over HTTPS, or on this machine.
pub(super) fn url(value: &Value) -> Option<String> {
    let link = value.as_str().filter(|link| link.len() <= 2048 && !link.contains(char::is_whitespace))?;
    let url = Url::parse(link).ok()?;
    let is_local = || matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    let is_safe = (link.starts_with("https://") || link.starts_with("http://") && is_local())
        && url.username().is_empty()
        && url.password().is_none();
    is_safe.then(|| link.to_owned())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn only_a_link_that_is_safe_to_show_counts() {
        let action = json!({"url": "https://panel.example/claim/1", "text": "Claim this server.", "expiresAt": 5});
        let read = OperatorAction::read(&action).unwrap();
        assert_eq!(
            (&*read.url, &*read.text, read.expires_at),
            ("https://panel.example/claim/1", "Claim this server.", 5)
        );
        assert!(!format!("{read:?}").contains("panel"));

        for (field, value) in [
            ("url", json!("http://panel.example/claim")),
            ("url", json!("https://user@panel.example/claim")),
            ("url", json!("javascript:alert(1)")),
            ("url", json!(format!("https://panel.example/{}", "a".repeat(2048)))),
            ("url", json!(7)),
            ("text", json!("")),
            ("text", json!("two\nlines")),
            ("text", json!("x".repeat(257))),
            ("expiresAt", json!(-1)),
            ("expiresAt", Value::Null),
        ] {
            let mut action = action.clone();
            action[field] = value;
            assert_eq!(OperatorAction::read(&action), None, "{action}");
        }
        assert!(url(&json!("http://[::1]:8080/claim")).is_some());
    }
}
