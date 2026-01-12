//! Provided metrics platform implementation
//!
//! Ported from: org/geysermc/geyser/util/metrics/ProvidedMetricsPlatform.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/metrics/ProvidedMetricsPlatform.java

use super::MetricsPlatform;
use crate::geyser::Geyser;

/// Metrics platform that gets configuration from Geyser config
///
/// Ported from: org/geysermc/geyser/util/metrics/ProvidedMetricsPlatform.java
pub struct ProvidedMetricsPlatform;

impl MetricsPlatform for ProvidedMetricsPlatform {
    fn enabled(&self) -> bool {
        Geyser::instance().config().enable_metrics
    }

    fn server_uuid(&self) -> String {
        Geyser::instance().config().metrics_uuid.to_string()
    }

    fn log_failed_requests(&self) -> bool {
        Geyser::instance().config().debug_mode
    }

    fn log_sent_data(&self) -> bool {
        Geyser::instance().config().debug_mode
    }

    fn log_response_status_text(&self) -> bool {
        Geyser::instance().config().debug_mode
    }
}
