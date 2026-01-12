//! Metrics collection platform abstraction
//!
//! Ported from: org/geysermc/geyser/util/metrics/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/util/metrics

pub mod platform;
pub mod provided_metrics_platform;

pub use platform::MetricsPlatform;
pub use provided_metrics_platform::ProvidedMetricsPlatform;
