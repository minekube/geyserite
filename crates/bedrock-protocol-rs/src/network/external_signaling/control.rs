//! What a provider asks of this host on its own: to help a player connect.
//!
//! Ported from: org/cloudburstmc/netty/signaling/control/AssistedJoin.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/control/AssistedJoin.java
//!
//! Ported from: org/cloudburstmc/netty/signaling/control/ControlJson.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/control/ControlJson.java

use std::fmt;
use std::net::SocketAddr;

use serde::de::{DeserializeSeed, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};

use super::admission::{is_ice_text, is_key_id, TOKEN_PREFIX};
use super::contract::{is_id, is_instance_id, text, whole, MAX_WHOLE};
use crate::network::nethernet::{parse_ip, IdentityPublicKey, Offer};

const MAX_BYTES: usize = 73_728;
const MAX_DEPTH: usize = 8;
const MAX_MEMBERS: usize = 32;
const MAX_OFFER_BYTES: usize = 65_536;
const MAX_CANDIDATES: usize = 32;

/// Reads a small document that has every name once and nothing but whole numbers.
fn read(wire: &str) -> Result<Value, String> {
    if wire.len() > MAX_BYTES {
        return Err("Invalid control size".to_owned());
    }
    let mut reader = serde_json::Deserializer::from_str(wire);
    let value = Bounded { depth: 0 }.deserialize(&mut reader).and_then(|value| reader.end().map(|()| value));
    value.map_err(|error| format!("Invalid control JSON: {error}"))
}

#[derive(Clone, Copy)]
struct Bounded {
    depth: usize,
}

impl<'de> DeserializeSeed<'de> for Bounded {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        if self.depth > MAX_DEPTH {
            return Err(D::Error::custom("it is too deep"));
        }
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Bounded {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("whole numbers only")
    }

    fn visit_bool<E>(self, value: bool) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Value, E> {
        if value > MAX_WHOLE {
            return Err(E::custom("a number is too large"));
        }
        Ok(value.into())
    }

    fn visit_str<E>(self, value: &str) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Value, A::Error> {
        let mut values = Vec::new();
        while let Some(value) = items.next_element_seed(Self { depth: self.depth + 1 })? {
            if values.len() == MAX_MEMBERS {
                return Err(A::Error::custom("a list is too long"));
            }
            values.push(value);
        }
        Ok(values.into())
    }

    fn visit_map<A: MapAccess<'de>>(self, mut members: A) -> Result<Value, A::Error> {
        let mut object = Map::new();
        while let Some(name) = members.next_key::<String>()? {
            if object.len() == MAX_MEMBERS || object.contains_key(&name) {
                return Err(A::Error::custom("an object repeats a name or has too many"));
            }
            let value = members.next_value_seed(Self { depth: self.depth + 1 })?;
            object.insert(name, value);
        }
        Ok(object.into())
    }
}

/// A player, or a check of the provider, who is about to connect and needs this host to start as well.
#[derive(Debug, Clone)]
pub(super) struct AssistedJoin {
    pub id: String,
    /// Which registration this is meant for.
    pub instance_id: String,
    pub generation: u64,
    pub incarnation: String,
    pub key_id: String,
    pub host_fingerprint: String,
    /// In milliseconds since 1970.
    pub expires_at: u64,
    /// The key the player will log in with. A check of the provider has none.
    pub login: Option<IdentityPublicKey>,
    /// What the client calls this side.
    pub local_ufrag: String,
    pub local_password: String,
    pub offer: String,
}

impl AssistedJoin {
    pub fn read(wire: &str) -> Result<Self, String> {
        let message = read(wire)?;
        if text(&message, "kind")? != "assisted-join" || whole(&message, "version")? != 1 {
            return Err("Invalid assisted join kind".to_owned());
        }
        let network_id = text(&message, "networkId")?;
        let login = match message.get("cpk") {
            None if network_id == "0" => None,
            Some(Value::String(key)) if is_network_id(network_id) => {
                let login = IdentityPublicKey::from_base64(key).filter(|login| login.to_base64() == *key);
                Some(login.ok_or("Invalid assisted CPK")?)
            }
            _ => return Err("Invalid assisted join identity".to_owned()),
        };
        let owned = |name| text(&message, name).map(str::to_owned);
        let join = Self {
            id: owned("id")?,
            instance_id: owned("instanceId")?,
            generation: whole(&message, "generation")?,
            incarnation: owned("incarnation")?,
            key_id: owned("keyId")?,
            host_fingerprint: owned("hostFingerprint")?,
            expires_at: whole(&message, "expiresAt")?,
            login,
            local_ufrag: owned("localUfrag")?,
            local_password: owned("localPassword")?,
            offer: owned("offer")?,
        };
        let valid = is_id(&join.id)
            && is_instance_id(&join.instance_id)
            && join.generation > 0
            && is_id(&join.incarnation)
            && is_key_id(&join.key_id)
            && is_fingerprint(&join.host_fingerprint)
            && join.expires_at > 0
            && is_ice_text(&join.local_ufrag, 4..=256)
            && is_ice_text(&join.local_password, 22..=256)
            && join.offer.len() <= MAX_OFFER_BYTES;
        if !valid {
            return Err("Invalid assisted join".to_owned());
        }
        let own_token = join.local_ufrag.strip_prefix(TOKEN_PREFIX).is_some_and(|rest| rest.starts_with(&join.key_id));
        if join.is_diagnostic() && (!own_token || join.offer.len() > super::diagnostics::MAX_OFFER_BYTES) {
            return Err("Invalid assisted diagnostic purpose".to_owned());
        }
        join.transport()?;
        Ok(join)
    }

    /// Whether the provider only checks its way to this host.
    pub fn is_diagnostic(&self) -> bool {
        self.login.is_none()
    }

    /// The client's side of the connection, and where it says it is.
    pub fn transport(&self) -> Result<(Offer, Vec<SocketAddr>), String> {
        let lines: Vec<&str> = self.offer.lines().collect();
        let one = |prefix: &str| only(&lines, prefix).ok_or("Ambiguous assisted offer");
        if lines.len() > 256
            || self.offer.contains('\0')
            || !is_data_channel_section(one("m=")?)
            || one("a=setup:")? != "actpass"
            || one("a=sctp-port:")? != "5000"
            || one("a=max-message-size:")? != "262144"
            || lines.contains(&"a=ice-lite")
        {
            return Err("Unsupported assisted offer".to_owned());
        }
        if !is_ice_text(one("a=ice-ufrag:")?, 4..=256)
            || !is_ice_text(one("a=ice-pwd:")?, 22..=256)
            || !is_fingerprint(one("a=fingerprint:")?)
        {
            return Err("Invalid assisted ICE/DTLS".to_owned());
        }
        let candidates = lines.iter().filter_map(|line| line.strip_prefix("a=candidate:"));
        let endpoints: Option<Vec<SocketAddr>> = candidates.map(endpoint).collect();
        let endpoints = endpoints.ok_or("Invalid assisted candidate")?;
        if endpoints.is_empty() {
            return Err("Assisted offer needs a numeric candidate".to_owned());
        }
        if endpoints.len() > MAX_CANDIDATES {
            return Err("Assisted candidate limit".to_owned());
        }
        Ok((Offer::parse(&self.offer)?, endpoints))
    }
}

/// What follows a prefix that exactly one line has.
pub(super) fn only<'a>(lines: &[&'a str], prefix: &str) -> Option<&'a str> {
    let mut found = lines.iter().filter_map(|line| line.strip_prefix(prefix));
    found.next().filter(|_| found.next().is_none())
}

pub(super) fn is_data_channel_section(media: &str) -> bool {
    let port =
        media.strip_prefix("application ").and_then(|rest| rest.strip_suffix(" UDP/DTLS/SCTP webrtc-datachannel"));
    port.is_some_and(|port| is_number(port, 5))
}

/// Digits alone, which `str::parse` is not that strict about.
pub(super) fn is_number(text: &str, most: usize) -> bool {
    (1..=most).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit())
}

pub(super) fn is_fingerprint(text: &str) -> bool {
    text.strip_prefix("sha-256 ").is_some_and(|digest| {
        digest.len() == 95
            && digest.split(':').count() == 32
            && digest.split(':').all(|byte| byte.len() == 2 && byte.bytes().all(|digit| digit.is_ascii_hexdigit()))
    })
}

/// Any 64-bit number but zero, written the one way.
fn is_network_id(text: &str) -> bool {
    is_number(text, 20) && !text.starts_with('0') && text.parse::<u64>().is_ok()
}

fn endpoint(candidate: &str) -> Option<SocketAddr> {
    let fields: Vec<&str> = candidate.split(' ').collect();
    let valid = (8..=24).contains(&fields.len())
        && fields[1] == "1"
        && fields[2].eq_ignore_ascii_case("UDP")
        && is_number(fields[5], 5)
        && fields[6] == "typ"
        && ["host", "srflx", "prflx", "relay"].contains(&fields[7]);
    let port: u16 = fields.get(5).filter(|_| valid)?.parse().ok().filter(|port| *port != 0)?;
    Some(SocketAddr::new(parse_ip(fields[4])?, port))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::network::nethernet::OperatorIdentity;

    const OFFER: &str = "v=0\r\nm=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\na=mid:0\r\na=setup:actpass\r\n\
        a=sctp-port:5000\r\na=max-message-size:262144\r\na=ice-ufrag:abcD\r\na=ice-pwd:abcdefghijklmnopqrstuv\r\n\
        a=fingerprint:sha-256 01:23:45:67:89:AB:CD:EF:01:23:45:67:89:AB:CD:EF:01:23:45:67:89:AB:CD:EF:01:23:45:67:89:AB:CD:EF\r\n\
        a=candidate:1 1 udp 2113937151 198.51.100.2 40000 typ srflx raddr 10.0.0.2 rport 40000\r\n\
        a=candidate:2 1 UDP 1 2001:db8::2 40001 typ host\r\n";

    fn join(change: impl FnOnce(&mut Value)) -> Result<AssistedJoin, String> {
        let mut join = json!({
            "kind": "assisted-join",
            "version": 1,
            "id": "0123456789abcdef0123456789abcdef",
            "instanceId": "host_01",
            "generation": 7,
            "incarnation": "fedcba9876543210fedcba9876543210",
            "keyId": "K001",
            "hostFingerprint": &OFFER[OFFER.find("sha-256").unwrap()..][..103],
            "expiresAt": MAX_WHOLE,
            "networkId": "18446744073709551615",
            "cpk": OperatorIdentity::generate("player").public_key().to_base64(),
            "localUfrag": "hostUfrag",
            "localPassword": "p".repeat(32),
            "offer": OFFER,
            "fromLaterVersions": [null, true, {"a": 1}],
        });
        change(&mut join);
        AssistedJoin::read(&join.to_string())
    }

    #[test]
    fn reads_who_needs_help() {
        let player = join(|_| {}).unwrap();
        assert!(!player.is_diagnostic());
        assert_eq!((player.generation, player.expires_at), (7, MAX_WHOLE));
        let (offer, endpoints) = player.transport().unwrap();
        assert_eq!(offer.ice_ufrag, "abcD");
        assert_eq!(endpoints, ["198.51.100.2:40000".parse().unwrap(), "[2001:db8::2]:40001".parse().unwrap()]);

        let as_check = |join: &mut Value| {
            join.as_object_mut().unwrap().remove("cpk");
            join["networkId"] = "0".into();
            join["localUfrag"] = "NXS1K001abc".into();
        };
        assert!(join(as_check).unwrap().is_diagnostic());
        assert!(join(|join| {
            as_check(join);
            join["localUfrag"] = "NXS1K002abc".into();
        })
        .is_err());
    }

    #[test]
    fn refuses_whatever_is_not_exactly_a_join() {
        for (field, value) in [
            ("kind", json!("assisted")),
            ("version", json!(2)),
            ("id", json!("0123456789ABCDEF0123456789abcdef")),
            ("instanceId", json!("a b")),
            ("generation", json!(0)),
            ("generation", json!(1.5)),
            ("generation", json!(-1)),
            ("incarnation", json!("")),
            ("keyId", json!("k001")),
            ("hostFingerprint", json!("sha-256 01:23")),
            ("expiresAt", json!(MAX_WHOLE + 1)),
            ("networkId", json!("0")),
            ("networkId", json!("01")),
            ("networkId", json!("18446744073709551616")),
            ("cpk", Value::Null),
            ("cpk", json!("AAAA")),
            ("localUfrag", json!("abc")),
            ("localPassword", json!("short")),
            ("offer", json!("v=0")),
            ("deep", json!([[[[[[[[[1]]]]]]]]])),
            ("long", json!(vec![0; 33])),
        ] {
            assert!(join(|join| join[field] = value.clone()).is_err(), "{field}: {value}");
        }
        let valid = join(|_| {}).map(|_| ()).and(Ok::<_, String>(json!({"a": 1}).to_string())).unwrap();
        assert!(read(&valid).is_ok());
        for broken in [r#"{"a":1,"a":1}"#, r#"{"a":1} x"#, "{\"a\":01}", "\u{feff}{}", r#"{"a":1e3}"#] {
            assert!(read(broken).is_err(), "{broken}");
        }
        assert!(read(&format!("\"{}\"", "x".repeat(MAX_BYTES))).is_err());
    }

    #[test]
    fn refuses_offers_that_leave_something_open() {
        for (from, to) in [
            ("a=setup:actpass", "a=setup:active"),
            ("a=mid:0", "a=ice-lite"),
            ("a=sctp-port:5000", "a=sctp-port:5001"),
            ("a=max-message-size:262144", "a=max-message-size:0"),
            ("a=mid:0", "a=setup:actpass"),
            ("application 9 UDP", "application x UDP"),
            ("198.51.100.2", "example.com"),
            ("40000 typ", "0 typ"),
            ("typ host", "typ other"),
            (" 1 udp ", " 1 tcp "),
            ("a=ice-ufrag:abcD", "a=ice-ufrag:a-cD"),
            ("a=candidate", "a=other"),
        ] {
            let altered = OFFER.replace(from, to);
            assert_ne!(altered, OFFER);
            assert!(join(|join| join["offer"] = altered.into()).is_err(), "{from} -> {to}");
        }
        let many = OFFER.to_owned() + &"a=candidate:3 1 UDP 1 198.51.100.3 1 typ host\r\n".repeat(31);
        assert_eq!(join(|join| join["offer"] = many.into()).unwrap_err(), "Assisted candidate limit");
    }
}
