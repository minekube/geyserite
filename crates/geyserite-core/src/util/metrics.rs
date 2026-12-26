//! Anonymous usage statistics for bStats, only if the config turns them on.
//!
//! Ported from: org/geysermc/geyser/util/metrics/ProvidedMetricsPlatform.java
//! Ported from: org/geysermc/geyser/GeyserImpl.java (`setupMetrics`)
//! Ported from: org/geysermc/geyser/util/metrics/MetricsPlatform.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/GeyserImpl.java
//!
//! The requests are the ones of bStats' `MetricsBase` 3.1.0.

use std::collections::BTreeMap;
use std::io::Write;
use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

use flate2::write::GzEncoder;
use flate2::Compression;
use geyserite_api::{PlatformType, SignalingMode};
use rand::Rng;
use serde_json::{json, Value};
use tokio::task::JoinHandle;

use super::{build_data, system};
use crate::config::GeyserConfig;
use crate::constants::BSTATS_ID;
use crate::geyser::Geyser;
use crate::text::GeyserLocale;

const REPORT_URL: &str = "https://bStats.org/api/v2/data/server-implementation";
const METRICS_VERSION: &str = "3.1.0";
const MINUTE: Duration = Duration::from_secs(60);
const PERIOD: Duration = MINUTE.saturating_mul(30);

/// Sends statistics until it is dropped.
pub struct Metrics(JoinHandle<()>);

/// What players use, by value.
#[derive(Default)]
struct Players {
    count: usize,
    platforms: BTreeMap<String, u32>,
    versions: BTreeMap<String, u32>,
}

impl Metrics {
    pub fn start(geyser: &'static Geyser, config: Arc<GeyserConfig>) -> Option<Self> {
        if !config.enable_metrics {
            return None;
        }
        Some(Self(tokio::spawn(async move {
            // Not everyone at once after a common restart time
            wait(MINUTE * 3..MINUTE * 6).await;
            send(geyser, &config).await;
            wait(Duration::ZERO..PERIOD).await;
            loop {
                send(geyser, &config).await;
                tokio::time::sleep(PERIOD).await;
            }
        })))
    }
}

async fn wait(between: Range<Duration>) {
    let time = rand::thread_rng().gen_range(between);
    tokio::time::sleep(time).await;
}

impl Drop for Metrics {
    fn drop(&mut self) {
        self.0.abort();
    }
}

async fn send(geyser: &Geyser, config: &GeyserConfig) {
    let mut players = Players::default();
    for session in geyser.session_manager().all_sessions() {
        players.count += 1;
        *players.platforms.entry(session.device_os().display_name().to_owned()).or_default() += 1;
        *players.versions.entry(session.bedrock_game_version()).or_default() += 1;
    }
    let report = report(config, &players);
    if config.debug_mode {
        tracing::info!("Sent bStats metrics data: {report}");
    }
    let answer = match post(&report).await {
        Ok(answer) => format!("Sent data to bStats and received response: {answer}"),
        Err(error) => format!("Could not submit bStats metrics data: {error:#}"),
    };
    if config.debug_mode {
        tracing::info!("{answer}");
    }
}

async fn post(report: &Value) -> anyhow::Result<String> {
    let mut body = GzEncoder::new(Vec::new(), Compression::default());
    body.write_all(report.to_string().as_bytes())?;
    let answer = reqwest::Client::new()
        .post(REPORT_URL)
        .header("Accept", "application/json")
        .header("Content-Encoding", "gzip")
        .header("Content-Type", "application/json")
        .header("User-Agent", "Metrics-Service/1")
        .timeout(Duration::from_secs(30))
        .body(body.finish()?)
        .send()
        .await?;
    Ok(answer.text().await?)
}

/// What is sent. Nothing in it identifies the server, except the id in the config.
fn report(config: &GeyserConfig, players: &Players) -> Value {
    let bedrock = &config.advanced.bedrock;
    let signaling = &config.bedrock.signaling;

    let mut proxies: BTreeMap<&str, u32> = BTreeMap::new();
    for (name, listed) in [
        ("haproxy", &bedrock.haproxy_protocol_whitelisted_ips),
        ("x-forwarded-for", &bedrock.signaling_trusted_proxies),
        ("webrtc-relays", &bedrock.webrtc_proxy_protocol_relays),
    ] {
        if !listed.is_empty() {
            proxies.insert(name, 1);
        }
    }
    if proxies.is_empty() {
        proxies.insert("none", 1);
    }
    let builtin = if signaling.mode == SignalingMode::Nxs {
        "nxs"
    } else if !signaling.builtin.https.certificate.trim().is_empty() {
        "https"
    } else if !bedrock.signaling_trusted_proxies.is_empty() {
        "http (reverse proxy)"
    } else {
        "http"
    };

    let mut charts = Vec::new();
    // bStats leaves out what is empty
    if players.count > 0 {
        charts.push(json!({ "chartId": "players", "data": { "value": players.count } }));
    }
    let mut pie = |id: &str, value: Value| charts.push(json!({ "chartId": id, "data": { "value": value } }));
    pie("authMode", json!(config.remote.auth_type));
    pie("defaultLocale", GeyserLocale::get_default_locale().into());
    pie("version", build_data::VERSION.into());
    pie("javaHaProxyProtocol", config.advanced.java.use_haproxy_protocol.to_string().into());
    pie("bedrockTransport", json!(config.bedrock.transport));
    let mut values = |id: &str, values: Value| {
        if values.as_object().is_some_and(|values| !values.is_empty()) {
            charts.push(json!({ "chartId": id, "data": { "values": values } }));
        }
    };
    let platform = PlatformType::Standalone.platform_name();
    values("platform", json!({ platform: { platform: 1 } }));
    values("bedrockProxies", json!(proxies));
    let mode = json!(signaling.mode);
    values("signalingMode", json!({ mode.as_str().unwrap_or_default(): { builtin: 1 } }));
    values("playerPlatform", json!(players.platforms));
    values("playerVersion", json!(players.versions));

    json!({
        "osName": std::env::consts::OS,
        "osArch": std::env::consts::ARCH,
        "osVersion": system::version(),
        "coreCount": std::thread::available_parallelism().map_or(1, usize::from),
        "service": { "id": BSTATS_ID, "customCharts": charts },
        "serverUUID": config.metrics_uuid,
        "metricsVersion": METRICS_VERSION,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chart(report: &Value, id: &str) -> Option<Value> {
        let charts = report["service"]["customCharts"].as_array().unwrap();
        charts.iter().find(|chart| chart["chartId"] == id).map(|chart| chart["data"].clone())
    }

    #[test]
    fn reports_what_java_does() {
        let mut config = GeyserConfig::default();
        config.advanced.bedrock.webrtc_proxy_protocol_relays = vec!["10.0.0.1".to_owned()];
        let mut players = Players { count: 2, ..Players::default() };
        players.platforms.insert("Android".to_owned(), 2);

        let report = report(&config, &players);
        assert_eq!(report["service"]["id"], 5273);
        assert_eq!(report["serverUUID"], json!(config.metrics_uuid));
        assert_eq!(chart(&report, "players"), Some(json!({ "value": 2 })));
        assert_eq!(chart(&report, "authMode"), Some(json!({ "value": "online" })));
        assert_eq!(chart(&report, "bedrockProxies"), Some(json!({ "values": { "webrtc-relays": 1 } })));
        assert_eq!(chart(&report, "signalingMode"), Some(json!({ "values": { "builtin": { "http": 1 } } })));
        assert_eq!(chart(&report, "playerPlatform"), Some(json!({ "values": { "Android": 2 } })));
        assert_eq!(chart(&report, "playerVersion"), None);
        assert!(!report.to_string().contains("10.0.0.1"));
    }

    #[test]
    fn is_off_by_default() {
        assert!(!GeyserConfig::default().enable_metrics);
    }
}
