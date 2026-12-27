//! Where the telemetry goes, from the config and the standard variables of OpenTelemetry
//!
//! No Java counterpart: Java Geyser only has the statistics of bStats.
//! <https://opentelemetry.io/docs/specs/otel/protocol/exporter/>

use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use url::Url;
use uuid::Uuid;

use crate::config::{PlayerIdentity, TelemetryConfig};
use crate::util::build_data;

/// What is sent to an address of its own
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    Metrics,
    Traces,
    Logs,
}

impl Signal {
    pub const ALL: [Self; 3] = [Self::Metrics, Self::Traces, Self::Logs];

    pub fn name(self) -> &'static str {
        match self {
            Self::Metrics => "metrics",
            Self::Traces => "traces",
            Self::Logs => "logs",
        }
    }
}

/// Has no `Debug`, as the headers are secrets, and the address can have one in it
pub struct Target {
    pub url: Url,
    pub headers: HeaderMap,
    pub timeout: Duration,
    pub is_compressed: bool,
}

/// Has no `Debug` either
pub struct Settings {
    /// In the order of [`Signal::ALL`]. Missing for what nobody wants.
    pub targets: [Option<Target>; 3],
    pub interval: Duration,
    /// What tells this instance apart from others
    pub resource: Vec<(String, String)>,
    pub player_identity: PlayerIdentity,
}

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);
/// A collector that never answers must not keep the rest waiting for much longer
const LONGEST_TIMEOUT: Duration = Duration::from_secs(60);
/// More often would only cost time
const SHORTEST_INTERVAL: Duration = Duration::from_secs(1);
const LONGEST_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

impl Settings {
    /// `None` if nobody asked for telemetry. What is wrong with the variables is only logged, without their values.
    pub fn read(config: &TelemetryConfig, variable: impl Fn(&str) -> Option<String>) -> Option<Self> {
        // As the specification wants it, an empty one is as good as none
        let variable =
            |name: &str| variable(name).map(|value| value.trim().to_owned()).filter(|value| !value.is_empty());
        if variable("OTEL_SDK_DISABLED").is_some_and(|value| value.eq_ignore_ascii_case("true")) {
            return None;
        }
        let targets = Signal::ALL.map(|signal| target(signal, config, &variable));
        if targets.iter().all(Option::is_none) {
            return None;
        }
        let interval = match number("OTEL_METRIC_EXPORT_INTERVAL", &variable) {
            Some(milliseconds) => Duration::from_millis(milliseconds),
            None => Duration::from_secs(config.interval.max(0) as u64),
        };
        Some(Self {
            targets,
            interval: interval.clamp(SHORTEST_INTERVAL, LONGEST_INTERVAL),
            resource: resource(&variable),
            player_identity: config.player_identity,
        })
    }
}

fn number(name: &str, variable: &impl Fn(&str) -> Option<String>) -> Option<u64> {
    let number = variable(name)?.parse().ok();
    if number.is_none() {
        tracing::warn!("{name} is ignored, as it is no number");
    }
    number
}

fn target(signal: Signal, config: &TelemetryConfig, variable: &impl Fn(&str) -> Option<String>) -> Option<Target> {
    let name = signal.name().to_uppercase();
    match variable(&format!("OTEL_{name}_EXPORTER")).as_deref() {
        None | Some("otlp") => {}
        Some("none") => return None,
        Some(_) => {
            tracing::warn!("OTEL_{name}_EXPORTER is neither otlp nor none, so no {} are sent", signal.name());
            return None;
        }
    }
    // The one for a single signal comes before the one for all of them
    let option = |option: &str| {
        [format!("OTEL_EXPORTER_OTLP_{name}_{option}"), format!("OTEL_EXPORTER_OTLP_{option}")]
            .into_iter()
            .find_map(|name| Some((variable(&name)?, name)))
    };
    let (address, setting) = option("ENDPOINT").or_else(|| {
        let endpoint = config.endpoint.trim();
        (!endpoint.is_empty()).then(|| (endpoint.to_owned(), "telemetry.endpoint".to_owned()))
    })?;
    // The address of a single signal is used as it is
    let is_whole = setting.contains(&name);
    let Some(url) = url_of(&address, (!is_whole).then_some(signal)) else {
        tracing::warn!(
            "{setting} is no address that starts with http:// or https://, so no {} are sent",
            signal.name()
        );
        return None;
    };
    if let Some((_, setting)) = option("PROTOCOL").filter(|(protocol, _)| protocol != "http/protobuf") {
        tracing::warn!(
            "{setting} has to be http/protobuf, so no {} are sent. Collectors expect it on port 4318.",
            signal.name()
        );
        return None;
    }
    let compression = option("COMPRESSION");
    if let Some((_, setting)) = compression.as_ref().filter(|(name, _)| !matches!(name.as_str(), "gzip" | "none")) {
        tracing::warn!("{setting} is ignored, as it is neither gzip nor none");
    }
    let timeout = option("TIMEOUT").and_then(|(_, setting)| number(&setting, variable));
    Some(Target {
        url,
        headers: option("HEADERS").map(|(headers, setting)| read_headers(&headers, &setting)).unwrap_or_default(),
        timeout: timeout.map_or(DEFAULT_TIMEOUT, Duration::from_millis).min(LONGEST_TIMEOUT),
        is_compressed: compression.is_some_and(|(name, _)| name == "gzip"),
    })
}

/// The address for a signal, below what is the same for all of them
fn url_of(address: &str, below: Option<Signal>) -> Option<Url> {
    let mut url = Url::parse(address).ok().filter(|url| matches!(url.scheme(), "http" | "https") && url.has_host())?;
    if let Some(signal) = below {
        url.path_segments_mut().ok()?.pop_if_empty().extend(["v1", signal.name()]);
    }
    Some(url)
}

/// `name=value,name=value`, with percent signs for special characters
fn read_headers(text: &str, setting: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    for header in text.split(',').filter(|header| !header.trim().is_empty()) {
        let read = header.split_once('=').and_then(|(name, value)| {
            let name = HeaderName::from_bytes(name.trim().as_bytes()).ok()?;
            let mut value = HeaderValue::from_bytes(&percent_decoded(value.trim())).ok()?;
            // Nobody shows it then, not even who logs a request
            value.set_sensitive(true);
            Some((name, value))
        });
        match read {
            Some((name, value)) => _ = headers.insert(name, value),
            None => tracing::warn!("One of the headers in {setting} is ignored, as it isn't written as name=value"),
        }
    }
    headers
}

fn percent_decoded(text: &str) -> Vec<u8> {
    let mut decoded = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let [byte, others @ ..] = rest {
        let hex = others.get(..2).filter(|_| *byte == b'%').and_then(|hex| std::str::from_utf8(hex).ok());
        let special = hex.and_then(|hex| u8::from_str_radix(hex, 16).ok());
        decoded.push(special.unwrap_or(*byte));
        rest = if special.is_some() { &others[2..] } else { others };
    }
    decoded
}

/// Who sends this. The variables come first, and nothing of the machine is added.
fn resource(variable: &impl Fn(&str) -> Option<String>) -> Vec<(String, String)> {
    let own = [
        ("service.name", "geyserite".to_owned()),
        ("service.version", build_data::VERSION.to_owned()),
        // Tells several instances with the same name apart
        ("service.instance.id", Uuid::new_v4().to_string()),
        ("telemetry.sdk.name", "geyserite".to_owned()),
        ("telemetry.sdk.language", "rust".to_owned()),
    ];
    let mut resource: Vec<(String, String)> = own.map(|(name, value)| (name.to_owned(), value)).into();
    let mut set = |name: &str, value: String| match resource.iter_mut().find(|(other, _)| other == name) {
        Some(attribute) => attribute.1 = value,
        None => resource.push((name.to_owned(), value)),
    };
    for attribute in variable("OTEL_RESOURCE_ATTRIBUTES").iter().flat_map(|attributes| attributes.split(',')) {
        if let Some((name, value)) = attribute.split_once('=') {
            set(name.trim(), String::from_utf8_lossy(&percent_decoded(value.trim())).into_owned());
        }
    }
    if let Some(name) = variable("OTEL_SERVICE_NAME") {
        set("service.name", name);
    }
    resource
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(endpoint: &str, variables: &[(&str, &str)]) -> Option<Settings> {
        let config = TelemetryConfig { endpoint: endpoint.to_owned(), ..Default::default() };
        let find =
            |name: &str| variables.iter().find(|(other, _)| *other == name).map(|(_, value)| (*value).to_owned());
        Settings::read(&config, find)
    }

    fn urls(endpoint: &str, variables: &[(&str, &str)]) -> Vec<String> {
        let settings = read(endpoint, variables).expect("it is on");
        settings
            .targets
            .iter()
            .map(|target| target.as_ref().map_or(String::new(), |target| target.url.to_string()))
            .collect()
    }

    const ENDPOINT: &str = "OTEL_EXPORTER_OTLP_ENDPOINT";

    #[test]
    fn is_off_until_somebody_names_a_collector() {
        assert!(read("", &[]).is_none());
        // These two are often set for everything on a machine
        assert!(read("", &[("OTEL_SERVICE_NAME", "proxy"), ("OTEL_RESOURCE_ATTRIBUTES", "a=b")]).is_none());
        assert!(read("", &[(ENDPOINT, " ")]).is_none());
        assert!(read("http://collector:4318", &[("OTEL_SDK_DISABLED", "True")]).is_none());
        for wrong in ["collector:4318", "ftp://collector", "http://"] {
            assert!(read(wrong, &[]).is_none(), "{wrong}");
        }
        assert!(read("http://collector:4317", &[("OTEL_EXPORTER_OTLP_PROTOCOL", "grpc")]).is_none());
        assert!(read("http://collector:4318", &[]).is_some());
    }

    #[test]
    fn finds_the_address_of_each_signal() {
        let all = ["metrics", "traces", "logs"];
        assert_eq!(urls("http://a:4318", &[]), all.map(|signal| format!("http://a:4318/v1/{signal}")));
        assert_eq!(
            urls("http://a", &[(ENDPOINT, "https://b/otlp/")]),
            all.map(|signal| format!("https://b/otlp/v1/{signal}"))
        );
        let some = [
            (ENDPOINT, "http://b:4318"),
            ("OTEL_EXPORTER_OTLP_TRACES_ENDPOINT", "http://traces:4318"),
            ("OTEL_LOGS_EXPORTER", "none"),
        ];
        assert_eq!(urls("", &some), ["http://b:4318/v1/metrics", "http://traces:4318/", ""]);
    }

    #[test]
    fn reads_the_options_of_a_signal_before_those_of_all() {
        let settings = read(
            "http://a",
            &[
                ("OTEL_EXPORTER_OTLP_HEADERS", "authorization=Basic%20abc%3D, x-tenant=1,broken"),
                ("OTEL_EXPORTER_OTLP_LOGS_HEADERS", "x-tenant=2"),
                ("OTEL_EXPORTER_OTLP_TIMEOUT", "1500"),
                ("OTEL_EXPORTER_OTLP_METRICS_TIMEOUT", "soon"),
                ("OTEL_EXPORTER_OTLP_COMPRESSION", "gzip"),
                ("OTEL_METRIC_EXPORT_INTERVAL", "15000"),
            ],
        );
        let settings = settings.unwrap();
        let [metrics, _, logs] = settings.targets.map(Option::unwrap);
        assert_eq!((metrics.headers.len(), logs.headers.len()), (2, 1));
        assert_eq!(metrics.headers["authorization"].as_bytes(), b"Basic abc=");
        assert_eq!(logs.headers["x-tenant"].as_bytes(), b"2");
        assert!(!format!("{:?}", metrics.headers).contains("abc"));
        assert_eq!((metrics.timeout, logs.timeout), (DEFAULT_TIMEOUT, Duration::from_millis(1500)));
        assert!(metrics.is_compressed);
        assert_eq!(settings.interval, Duration::from_secs(15));
    }

    #[test]
    fn tells_who_it_is() {
        let name = |variables: &[(&str, &str)]| {
            let resource = read("http://a", variables).unwrap().resource;
            let find = |name: &str| resource.iter().find(|(other, _)| other == name).map(|(_, value)| value.clone());
            (find("service.name").unwrap(), find("deployment.environment.name"))
        };
        assert_eq!(name(&[]), ("geyserite".to_owned(), None));
        let attributes = ("OTEL_RESOURCE_ATTRIBUTES", "service.name=a,deployment.environment.name=my%20test");
        assert_eq!(name(&[attributes]), ("a".to_owned(), Some("my test".to_owned())));
        assert_eq!(name(&[attributes, ("OTEL_SERVICE_NAME", "b")]).0, "b");
    }
}
