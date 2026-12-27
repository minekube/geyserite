//! What a host registers and runs with.
//!
//! Ported from: org/cloudburstmc/netty/signaling/provider/ProviderRuntimeConfiguration.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/provider/ProviderRuntimeConfiguration.java
//!
//! Ported from: org/cloudburstmc/netty/signaling/ProviderClient.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/ProviderClient.java

use std::collections::BTreeMap;
use std::fmt;
use std::net::SocketAddr;

use serde_json::{json, Map, Value};

use super::announcer::Finding;
use super::origin::{canonicalize, is_loopback};
use crate::network::nethernet::{resolve_advertised, scope, Scope};

const MAX_LABEL: usize = 128;
const MAX_TOKEN: usize = 16_384;
const MAX_CAPACITY: u32 = 1_000_000;
const MAX_PROTOCOLS: usize = 512;

/// What the operator of a host decides.
#[derive(Clone)]
pub struct Settings {
    /// The origin of the provider, such as `https://provider.example`.
    pub endpoint: String,
    /// Proves to the provider whose host this is. Empty registers without an account.
    pub token: String,
    /// What to call the host at first. Empty takes the name of the machine.
    pub label: String,
    /// Where players reach the host. Empty finds that out.
    pub advertised_addresses: Vec<String>,
    /// Let the provider check whether players could connect.
    pub connection_checks: bool,
    /// Ask the provider's STUN servers for the public address.
    pub stun_discovery: bool,
    /// Let the provider help players to connect.
    pub assisted_joins: bool,
    /// For hosts that do not keep their state.
    pub deregister_on_shutdown: bool,
    pub location: Option<Location>,
    pub bedrock_protocols: BedrockProtocols,
    pub software: Software,
    /// How many players the host takes.
    pub capacity: u32,
}

/// Settings that were checked.
#[derive(Clone)]
pub(super) struct Config {
    pub origin: String,
    pub token: Option<String>,
    pub label: Option<String>,
    pub configured: Vec<SocketAddr>,
    pub finding: Finding,
    pub connection_checks: bool,
    pub deregister_on_shutdown: bool,
    pub location: Option<Location>,
    pub bedrock_protocols: BedrockProtocols,
    pub software: Software,
    pub capacity: u32,
}

impl Settings {
    /// Also returns what the operator should know about settings that were left out.
    pub(super) async fn resolve(self, port: u16, relayed: bool) -> Result<(Config, Option<String>), String> {
        let origin = canonicalize(&self.endpoint)
            .map_err(|_| "nxs.endpoint must be an HTTPS origin (HTTP is allowed only on loopback)")?;
        let token = Some(self.token.trim().to_owned()).filter(|token| !token.is_empty());
        let is_token = |token: &String| token.len() <= MAX_TOKEN && !token.contains(|c: char| c <= ' ' || c == '\x7f');
        if !token.iter().all(is_token) {
            return Err("nxs.token must contain one non-empty bearer token".to_owned());
        }
        // Both contact clients or publish an address around the relays
        let finding = Finding {
            stun: self.stun_discovery && !relayed,
            assisted: self.assisted_joins && !relayed,
            local_provider: is_loopback(&origin),
        };
        if self.connection_checks && !origin.starts_with("https://") {
            return Err("Invalid nxs settings: Diagnostics require HTTPS".to_owned());
        }
        if self.capacity > MAX_CAPACITY {
            return Err("Invalid inherited routing capacity".to_owned());
        }

        let resolved = resolve_advertised(&self.advertised_addresses).await.map_err(|error| error.to_string())?;
        let mut configured: Vec<SocketAddr> = Vec::new();
        for mut endpoint in resolved {
            if endpoint.port() == 0 {
                endpoint.set_port(port);
            }
            if !configured.contains(&endpoint) {
                configured.push(endpoint);
            }
        }
        // The list also serves built-in signaling, where a client on this machine can use loopback
        let mut left_out = None;
        if !finding.local_provider || finding.stun || finding.assisted {
            let is_local = |endpoint: &SocketAddr| scope(endpoint.ip()) == Scope::Loopback;
            let (local, reachable): (Vec<_>, Vec<_>) = configured.into_iter().partition(is_local);
            configured = reachable;
            if !local.is_empty() {
                let skipped: Vec<String> = local.iter().map(SocketAddr::to_string).collect();
                left_out = Some(format!(
                    "Not announcing {} through the signaling service: players on other machines cannot reach a loopback \
                     address.",
                    skipped.join(", ")
                ));
            }
        }
        let config = Config {
            origin,
            token,
            label: label(&self.label, own_name())?,
            configured,
            finding,
            connection_checks: self.connection_checks,
            deregister_on_shutdown: self.deregister_on_shutdown,
            location: self.location,
            bedrock_protocols: self.bedrock_protocols,
            software: self.software,
            capacity: self.capacity.max(1),
        };
        Ok((config, left_out))
    }
}

fn label(configured: &str, machine: Option<String>) -> Result<Option<String>, String> {
    let configured = configured.trim();
    if configured.chars().count() > MAX_LABEL {
        return Err(format!("The NXS label allows at most {MAX_LABEL} characters"));
    }
    let label = if configured.is_empty() { machine.unwrap_or_default() } else { configured.to_owned() };
    let label: String = label.trim().chars().take(MAX_LABEL).collect();
    Ok(Some(label).filter(|label| !label.is_empty()))
}

/// What the container or the machine is called.
fn own_name() -> Option<String> {
    std::env::var("HOSTNAME").ok().filter(|name| !name.trim().is_empty()).or_else(machine_name)
}

#[cfg(unix)]
fn machine_name() -> Option<String> {
    Some(rustix::system::uname().nodename().to_str().ok()?.to_owned())
}

#[cfg(not(unix))]
fn machine_name() -> Option<String> {
    std::env::var("COMPUTERNAME").ok()
}

/// The token stays out of logs.
impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Config({}, with a token: {})", self.origin, self.token.is_some())
    }
}

/// The host software, as the provider should show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Software {
    pub name: String,
    pub version: String,
}

impl Software {
    pub(super) fn to_json(&self) -> Value {
        json!({"name": self.name, "version": self.version})
    }
}

/// Where the operator says the host runs: a country, coordinates or both.
#[derive(Debug, Clone, PartialEq)]
pub struct Location {
    country: Option<String>,
    city: Option<String>,
    /// Latitude and longitude.
    coordinates: Option<(f64, f64)>,
}

impl Location {
    /// Reads the keys `country`, `city`, `latitude` and `longitude`. `None` when nothing is set.
    pub fn read(settings: &BTreeMap<String, String>) -> Result<Option<Self>, String> {
        if settings.is_empty() {
            return Ok(None);
        }
        let invalid = || "Invalid location".to_owned();
        if settings.keys().any(|key| !["country", "city", "latitude", "longitude"].contains(&key.as_str())) {
            return Err("Unknown location key".to_owned());
        }
        let text = |key: &str| settings.get(key).map(|value| value.trim());
        let number = |key| text(key).map(|value| value.parse::<f64>().map_err(|_| invalid())).transpose();
        let coordinates = match (number("latitude")?, number("longitude")?) {
            (Some(latitude), Some(longitude)) if latitude.abs() <= 90.0 && longitude.abs() <= 180.0 => {
                Some((latitude, longitude))
            }
            (None, None) => None,
            _ => return Err(invalid()),
        };
        let country = text("country").map(str::to_uppercase);
        let city = text("city").map(str::to_owned);
        let is_country = |country: &String| country.len() == 2 && country.bytes().all(|b| b.is_ascii_uppercase());
        let is_city =
            |city: &String| (1..=120).contains(&city.chars().count()) && !city.contains(|c: char| c.is_ascii_control());
        let has_place = country.is_some() || coordinates.is_some();
        if !has_place || !country.iter().all(is_country) || !city.iter().all(is_city) {
            return Err(invalid());
        }
        Ok(Some(Self { country, city, coordinates }))
    }

    pub(super) fn to_json(&self) -> Value {
        let mut json = Map::new();
        for (key, value) in [("country", &self.country), ("city", &self.city)] {
            if let Some(value) = value {
                json.insert(key.to_owned(), value.as_str().into());
            }
        }
        if let Some((latitude, longitude)) = self.coordinates {
            json.insert("latitude".to_owned(), latitude.into());
            json.insert("longitude".to_owned(), longitude.into());
        }
        json.into()
    }
}

/// The protocols a login is accepted with, which a provider may advertise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BedrockProtocols {
    accepted: Vec<i32>,
    version: String,
}

impl BedrockProtocols {
    /// `accepted` lists every protocol, as their numbers have gaps. `version` is the game version of
    /// the highest one.
    pub fn new(mut accepted: Vec<i32>, version: String) -> Result<Self, String> {
        accepted.sort_unstable();
        accepted.dedup();
        let is_version = (1..=64).contains(&version.chars().count()) && !version.contains(char::is_control);
        if !(1..=MAX_PROTOCOLS).contains(&accepted.len()) || accepted[0] < 1 || !is_version {
            return Err("Invalid Bedrock protocols".to_owned());
        }
        Ok(Self { accepted, version })
    }

    pub(super) fn to_json(&self) -> Value {
        json!({"accepted": self.accepted, "version": self.version})
    }
}

/// Ported from: org/cloudburstmc/netty/signaling/provider/ProviderRuntimeConfigurationTest.java
#[cfg(test)]
pub(super) mod tests {
    use super::*;

    const PROVIDER: &str = "https://signal.example.net";

    /// Everything optional is off.
    pub fn settings(endpoint: &str) -> Settings {
        Settings {
            endpoint: endpoint.to_owned(),
            token: String::new(),
            label: "Example".to_owned(),
            advertised_addresses: Vec::new(),
            connection_checks: false,
            stun_discovery: false,
            assisted_joins: false,
            deregister_on_shutdown: false,
            location: None,
            bedrock_protocols: BedrockProtocols::new(vec![818, 819, 2225], "26.60".to_owned()).unwrap(),
            software: Software { name: "fixture".to_owned(), version: "1.0".to_owned() },
            capacity: 20,
        }
    }

    fn advertising(endpoint: &str, addresses: &[&str]) -> Settings {
        let advertised_addresses = addresses.iter().map(ToString::to_string).collect();
        Settings { advertised_addresses, ..settings(endpoint) }
    }

    fn endpoints(config: &Config) -> Vec<String> {
        config.configured.iter().map(SocketAddr::to_string).collect()
    }

    #[tokio::test]
    async fn the_provider_has_to_be_a_secure_origin() {
        for endpoint in [
            "http://signal.example.net",
            "signal.example.net",
            "https://signal.example.net/path",
            "https://user@signal.example.net",
            "https://xn--bcher-kva.example",
            "https://010.0.0.1",
        ] {
            let refused = settings(endpoint).resolve(20000, false).await.err();
            assert_eq!(
                refused.as_deref(),
                Some("nxs.endpoint must be an HTTPS origin (HTTP is allowed only on loopback)"),
                "{endpoint}"
            );
        }
        let (config, _) = settings("http://127.0.0.1:8080").resolve(20000, false).await.unwrap();
        assert_eq!(config.origin, "http://127.0.0.1:8080");
        assert!(config.finding.local_provider);

        let checked = Settings { connection_checks: true, ..settings("http://127.0.0.1:8080") };
        let refused = checked.resolve(20000, false).await.err();
        assert_eq!(refused.as_deref(), Some("Invalid nxs settings: Diagnostics require HTTPS"));
    }

    #[tokio::test]
    async fn addresses_without_a_port_are_on_the_webrtc_port() {
        let listed =
            advertising(PROVIDER, &["8.8.8.8:29133", "[2606:4700:4700::1111]:39133", "8.8.8.8:29133", "1.1.1.1"]);
        let (config, left_out) = listed.resolve(20000, false).await.unwrap();
        assert_eq!(endpoints(&config), ["8.8.8.8:29133", "[2606:4700:4700::1111]:39133", "1.1.1.1:20000"]);
        assert_eq!(left_out, None);
        for unusable in ["nothing.invalid:19133", "::1:19133", "1.1.1.1:0", "1.1.1.1:65536", "1.1.1.1:1.5"] {
            assert!(advertising(PROVIDER, &[unusable]).resolve(20000, false).await.is_err(), "{unusable}");
        }
    }

    #[tokio::test]
    async fn loopback_that_players_could_not_reach_is_left_out() {
        let mixed = advertising(PROVIDER, &["127.0.0.1", "1.1.1.1", "[::1]:29133"]);
        let (config, left_out) = mixed.resolve(20000, false).await.unwrap();
        assert_eq!(endpoints(&config), ["1.1.1.1:20000"]);
        assert!(left_out.unwrap().starts_with("Not announcing 127.0.0.1:20000, [::1]:29133 through"));

        // A provider on this machine takes it, unless the public address is looked for
        let local = advertising("http://127.0.0.1:8080", &["127.0.0.1"]);
        let (config, left_out) = local.clone().resolve(20000, false).await.unwrap();
        assert_eq!((endpoints(&config).len(), left_out), (1, None));
        let (config, left_out) = Settings { stun_discovery: true, ..local }.resolve(20000, false).await.unwrap();
        assert!(config.configured.is_empty() && left_out.is_some());
    }

    #[tokio::test]
    async fn behind_relays_nothing_goes_around_them() {
        let settings = Settings { assisted_joins: true, stun_discovery: true, ..settings(PROVIDER) };
        let finding = |stun, assisted| Finding { stun, assisted, local_provider: false };
        assert_eq!(settings.clone().resolve(19132, false).await.unwrap().0.finding, finding(true, true));
        assert_eq!(settings.resolve(19132, true).await.unwrap().0.finding, finding(false, false));
    }

    #[tokio::test]
    async fn the_token_is_one_word_that_is_never_shown() {
        let token = |token: &str| Settings { token: token.to_owned(), ..settings(PROVIDER) }.resolve(1, false);
        let (config, _) = token(" configured-secret\n").await.unwrap();
        assert_eq!(config.token.as_deref(), Some("configured-secret"));
        assert!(!format!("{config:?}").contains("configured-secret"));
        assert_eq!(token(" ").await.unwrap().0.token, None);
        assert_eq!(
            token("bad secret").await.err().as_deref(),
            Some("nxs.token must contain one non-empty bearer token")
        );
    }

    #[test]
    fn a_host_is_called_what_its_machine_is_unless_it_has_a_label() {
        let machine = |name: &str| Some(name.to_owned());
        assert_eq!(label(" lobby-0 ", machine("pod")), Ok(machine("lobby-0")));
        assert_eq!(label(" ", machine("pod")), Ok(machine("pod")));
        assert_eq!(label("", machine(&"x".repeat(200))), Ok(machine(&"x".repeat(128))));
        assert_eq!(label("", None), Ok(None));
        assert!(label(&"x".repeat(129), None).is_err());
        assert!(!machine_name().unwrap().is_empty());
    }

    #[test]
    fn a_location_is_a_country_or_coordinates() {
        let read = |settings: &[(&str, &str)]| {
            let settings = settings.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect();
            Location::read(&settings).map(|location| location.map(|location| location.to_json()))
        };
        assert_eq!(read(&[]), Ok(None));
        assert_eq!(
            read(&[("country", " nl "), ("city", "Delft")]),
            Ok(Some(json!({"country": "NL", "city": "Delft"})))
        );
        assert_eq!(
            read(&[("latitude", "52.5"), ("longitude", "-4")]),
            Ok(Some(json!({"latitude": 52.5, "longitude": -4.0})))
        );
        for invalid in [
            &[("city", "Delft")][..],
            &[("country", "Netherlands")],
            &[("latitude", "52")],
            &[("latitude", "91"), ("longitude", "0")],
            &[("latitude", "NaN"), ("longitude", "0")],
            &[("latitude", "north"), ("longitude", "0")],
            &[("country", "NL"), ("city", "")],
            &[("country", "NL"), ("region", "ZH")],
        ] {
            assert!(read(invalid).is_err(), "{invalid:?}");
        }
    }

    #[test]
    fn protocols_are_listed_in_order() {
        let protocols = BedrockProtocols::new(vec![819, 818, 819], "26.60".to_owned()).unwrap();
        assert_eq!(protocols.to_json(), json!({"accepted": [818, 819], "version": "26.60"}));
        assert!(BedrockProtocols::new(Vec::new(), "26.60".to_owned()).is_err());
        assert!(BedrockProtocols::new(vec![0], "26.60".to_owned()).is_err());
        assert!(BedrockProtocols::new(vec![818], String::new()).is_err());
    }
}
