//! What a provider's documents have to carry, and what a host says about itself.
//!
//! Ported from: org/cloudburstmc/netty/signaling/ProviderContract.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/ProviderContract.java
//!
//! Ported from: org/cloudburstmc/netty/signaling/ProtocolExtensions.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/ProtocolExtensions.java
//!
//! Ported from: org/cloudburstmc/netty/signaling/CheckInSchedule.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/CheckInSchedule.java
//!
//! Ported from: org/cloudburstmc/netty/signaling/ServerStatus.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/ServerStatus.java

use std::time::Duration;

use serde::Deserialize;
use serde_json::{json, Map, Value};

use super::crypto::{PROTOCOL, SIGNATURE};

const MAX_EXTENSION_BYTES: usize = 16_384;
const MAX_EXTENSIONS: usize = 16;

pub(super) const DISCOVERY: &[&str] = &["provider", "protocols", "signatures", "authorization", "limits"];
pub(super) const CHALLENGE: &[&str] = &[
    "protocol",
    "signature",
    "challengeId",
    "nonce",
    "audience",
    "thumbprint",
    "context",
    "contextDigest",
    "expiresAt",
    "serverTime",
    "pow",
];
pub(super) const REGISTRATION: &[&str] =
    &["protocol", "provider", "registrationId", "instanceId", "keyId", "leaseGeneration"];

/// The largest number every implementation of the protocol can tell from the next one.
pub(super) const MAX_WHOLE: u64 = (1 << 53) - 1;

/// Whether this is the hexadecimal name of a run of the host, or of a join.
pub(super) fn is_id(text: &str) -> bool {
    text.len() == 32 && text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Whether a provider may call a host that.
pub(super) fn is_instance_id(text: &str) -> bool {
    (1..=128).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}

/// Checks that a document has these fields and speaks this protocol.
pub(super) fn require(document: &Value, fields: &[&str]) -> Result<(), String> {
    if let Some(field) = fields.iter().find(|field| document[**field].is_null()) {
        return Err(format!("Missing required provider field: {field}"));
    }
    for (field, expected) in [("protocol", PROTOCOL), ("signature", SIGNATURE)] {
        if fields.contains(&field) && document[field] != expected {
            return Err(format!("Unsupported provider field: {field}"));
        }
    }
    Ok(())
}

/// A text the document has to carry.
pub(super) fn text<'a>(document: &'a Value, field: &str) -> Result<&'a str, String> {
    document[field].as_str().ok_or_else(|| format!("Invalid provider field: {field}"))
}

/// A whole number the document has to carry. JSON may write one as `1000.0`.
pub(super) fn whole(document: &Value, field: &str) -> Result<u64, String> {
    let value = &document[field];
    value
        .as_u64()
        .or_else(|| value.as_f64().filter(|n| n.fract() == 0.0 && (0.0..9e15).contains(n)).map(|n| n as u64))
        .filter(|number| *number <= MAX_WHOLE)
        .ok_or_else(|| format!("Invalid provider field: {field}"))
}

/// The extensions of a document, checked. An extension this host has to understand is refused, as
/// it understands none that it could not do without.
pub(super) fn extensions(document: &Value) -> Result<Map<String, Value>, String> {
    let extensions = match document.get("extensions") {
        None => return Ok(Map::new()),
        Some(Value::Object(extensions)) => extensions,
        Some(_) => return Err("Invalid extensions object".to_owned()),
    };
    if extensions.len() > MAX_EXTENSIONS || document["extensions"].to_string().len() > MAX_EXTENSION_BYTES {
        return Err("Extensions exceed limits".to_owned());
    }
    for (namespace, extension) in extensions {
        if !is_namespace(namespace) {
            return Err("Invalid extension namespace".to_owned());
        }
        let version = whole(extension, "version").is_ok_and(|version| (1..1_000_000_000).contains(&version));
        match extension["critical"].as_bool() {
            Some(false) if version && extension["data"].is_object() => {}
            Some(true) if version => return Err(format!("Unsupported required extension: {namespace}")),
            _ => return Err("Invalid extension envelope".to_owned()),
        }
    }
    Ok(extensions.clone())
}

/// Two to eight labels, such as `dev.opencollab.nxs.websocket`.
fn is_namespace(name: &str) -> bool {
    let label = |label: &str| {
        label.starts_with(|c: char| c.is_ascii_lowercase())
            && label.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    name.len() <= 128 && (2..=8).contains(&name.split('.').count()) && name.split('.').all(label)
}

/// When the provider wants to hear from a host next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CheckInSchedule {
    pub after: Duration,
    /// How long the provider keeps the host without another check-in.
    pub lease: Duration,
    /// The least time between two check-ins.
    pub min_update_interval: Duration,
}

impl CheckInSchedule {
    /// The schedule of a heartbeat's response, if it has one.
    pub fn parse(response: &Value) -> Result<Option<Self>, String> {
        let Some(check_in) = response.get("checkIn") else {
            return Ok(None);
        };
        let invalid = |_| "Invalid provider check-in schedule".to_owned();
        let after = whole(check_in, "afterMillis").map_err(invalid)?;
        let lease = whole(check_in, "leaseMillis").map_err(invalid)?;
        let minimum = whole(check_in, "minUpdateIntervalMillis").map_err(invalid)?;
        let valid = (1000..=86_400_000).contains(&after)
            && (1000..=after).contains(&minimum)
            && lease > after
            && lease - after <= 300_000;
        if !valid {
            return Err(invalid(String::new()));
        }
        Ok(Some(Self {
            after: Duration::from_millis(after),
            lease: Duration::from_millis(lease),
            min_update_interval: Duration::from_millis(minimum),
        }))
    }
}

/// What a server list shows about this server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedStatus {
    name: String,
    level: String,
    max_players: u32,
    game_type: u8,
}

impl ListedStatus {
    /// Reads what [`Self::to_json`] writes.
    pub fn read(json: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Snapshot {
            name: String,
            level: String,
            #[serde(default)]
            max_player_count: u32,
            #[serde(default)]
            game_type: u8,
        }
        let read: Snapshot = serde_json::from_str(json).map_err(|error| error.to_string())?;
        Self::new(read.name, read.level, read.max_player_count, read.game_type)
    }

    /// `game_type` is 0 for survival, 1 for creative and 2 for adventure.
    pub fn new(name: String, level: String, max_players: u32, game_type: u8) -> Result<Self, String> {
        let readable = |text: &str| text.chars().count() <= 128 && !text.contains(char::is_control);
        if name.is_empty() || !readable(&name) || !readable(&level) || max_players > 1_000_000 || game_type > 2 {
            return Err("Invalid complete server status snapshot".to_owned());
        }
        Ok(Self { name, level, max_players, game_type })
    }

    pub fn to_json(&self) -> Value {
        json!({
            "name": self.name,
            "level": self.level,
            "maxPlayerCount": self.max_players,
            "gameType": self.game_type
        })
    }
}

/// Ported from: org/cloudburstmc/netty/signaling/ProtocolExtensionsTest.java
#[cfg(test)]
mod tests {
    use super::*;

    fn with(extension: Value) -> Value {
        json!({"extensions": {"org.example.feature": extension}})
    }

    #[test]
    fn a_document_needs_its_fields_and_this_protocol() {
        let fixture = super::super::testing::fixture("nxs-v1");
        let mut challenge = fixture["challenge"].clone();
        assert_eq!(require(&challenge, CHALLENGE), Ok(()));
        challenge["signature"] = json!("another");
        assert_eq!(require(&challenge, CHALLENGE), Err("Unsupported provider field: signature".to_owned()));
        challenge["nonce"] = Value::Null;
        assert_eq!(require(&challenge, CHALLENGE), Err("Missing required provider field: nonce".to_owned()));
        assert_eq!(require(&fixture["fleetExamples"]["registration"], REGISTRATION), Ok(()));
    }

    #[test]
    fn unknown_extensions_are_fine_unless_they_are_required() {
        assert_eq!(extensions(&json!({})), Ok(Map::new()));
        let optional = with(json!({"version": 17, "critical": false, "data": {"anything": true}}));
        assert_eq!(extensions(&optional).unwrap().len(), 1);
        for refused in [
            json!({"version": 1, "critical": true, "data": {}}),
            json!({"version": 1.5, "critical": false, "data": {}}),
            json!({"version": 0, "critical": false, "data": {}}),
            json!({"version": 1, "critical": "false", "data": {}}),
            json!({"version": 1, "critical": false, "data": []}),
            json!([]),
        ] {
            assert!(extensions(&with(refused.clone())).is_err(), "{refused}");
        }
        assert!(extensions(&json!({"extensions": []})).is_err());
        let fine = json!({"version": 1, "critical": false, "data": {}});
        for name in ["example", "Org.example", "org..example", "org.1example", "a.b.c.d.e.f.g.h.i"] {
            assert!(extensions(&json!({"extensions": {name: fine}})).is_err(), "{name}");
        }
    }

    #[test]
    fn extensions_are_limited_in_size_and_number() {
        let long = "x".repeat(MAX_EXTENSION_BYTES);
        assert!(extensions(&with(json!({"version": 1, "critical": false, "data": {"text": long}}))).is_err());
        let many = |count: usize| {
            let fine = json!({"version": 1, "critical": false, "data": {}});
            let named = (0..count).map(|i| (format!("org.example.feature{i}"), fine.clone())).collect();
            json!({"extensions": Value::Object(named)})
        };
        assert!(extensions(&many(16)).is_ok());
        assert!(extensions(&many(17)).is_err());
    }

    /// Ported from: org/cloudburstmc/netty/signaling/CheckInScheduleTest.java
    #[test]
    fn a_schedule_is_the_providers_choice_within_limits() {
        let parse = |after: Value, lease: u64| {
            let check_in = json!({"afterMillis": after, "leaseMillis": lease, "minUpdateIntervalMillis": 1000});
            CheckInSchedule::parse(&json!({"checkIn": check_in}))
        };
        for after in [45_000, 900_000, 3_600_000] {
            let schedule = parse(json!(after), after + 30_000).unwrap().unwrap();
            assert_eq!(schedule.after, Duration::from_millis(after));
            assert_eq!(schedule.lease, Duration::from_millis(after + 30_000));
        }
        assert!(parse(json!(0), 30_000).is_err());
        assert!(parse(json!(86_400_001), 86_430_001).is_err());
        assert!(parse(json!(900_000.5), 930_000).is_err());
        assert!(parse(json!(900_000), 900_000).is_err());
        assert!(parse(json!(900_000), 1_200_001).is_err());
        assert_eq!(CheckInSchedule::parse(&json!({})), Ok(None));
    }

    #[test]
    fn a_listed_status_is_short_and_printable() {
        let status = |name: &str, level: &str, players, game| {
            ListedStatus::new(name.to_owned(), level.to_owned(), players, game)
        };
        assert_eq!(
            status("Lobby", "", 30, 0).unwrap().to_json(),
            json!({"name": "Lobby", "level": "", "maxPlayerCount": 30, "gameType": 0})
        );
        assert!(status(&"é".repeat(128), "world", 1_000_000, 2).is_ok());
        assert!(status("", "world", 30, 0).is_err());
        assert!(status(&"é".repeat(129), "world", 30, 0).is_err());
        assert!(status("two\nlines", "world", 30, 0).is_err());
        assert!(status("Lobby", "world", 1_000_001, 0).is_err());
        assert!(status("Lobby", "world", 30, 3).is_err());
    }
}
