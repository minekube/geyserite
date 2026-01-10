//! Metrics platform trait for collecting statistics
//!
//! Ported from: org/geysermc/geyser/util/metrics/MetricsPlatform.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/metrics/MetricsPlatform.java

use crate::util::PlatformType;

/// Platform abstraction for metrics collection
///
/// Provides configuration for metrics reporting to bStats or similar services.
pub trait MetricsPlatform {
    /// Whether metrics collection is enabled
    fn enabled(&self) -> bool;

    /// Get the server UUID for metrics identification
    fn server_uuid(&self) -> String;

    /// Whether to log failed metrics requests
    fn log_failed_requests(&self) -> bool;

    /// Whether to log sent metrics data
    fn log_sent_data(&self) -> bool;

    /// Whether to log response status text
    fn log_response_status_text(&self) -> bool;

    /// Whether to disable relocation check
    ///
    /// We're not relocating on Geyser-Standalone, and using JiJ on modded platforms
    fn disable_relocate_check(&self, platform_type: &PlatformType) -> bool {
        let name = &platform_type.platform_name;
        name == "Fabric" || name == "NeoForge" || name == "Standalone"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestMetricsPlatform;

    impl MetricsPlatform for TestMetricsPlatform {
        fn enabled(&self) -> bool {
            true
        }

        fn server_uuid(&self) -> String {
            "test-uuid".to_string()
        }

        fn log_failed_requests(&self) -> bool {
            false
        }

        fn log_sent_data(&self) -> bool {
            false
        }

        fn log_response_status_text(&self) -> bool {
            false
        }
    }

    #[test]
    fn test_disable_relocate_check() {
        let platform = TestMetricsPlatform;

        assert!(platform.disable_relocate_check(&PlatformType::standalone()));
        assert!(platform.disable_relocate_check(&PlatformType::fabric()));
        assert!(platform.disable_relocate_check(&PlatformType::neoforge()));
        assert!(!platform.disable_relocate_check(&PlatformType::spigot()));
        assert!(!platform.disable_relocate_check(&PlatformType::bungeecord()));
    }

    #[test]
    fn test_trait_implementation() {
        let platform = TestMetricsPlatform;

        assert!(platform.enabled());
        assert_eq!(platform.server_uuid(), "test-uuid");
        assert!(!platform.log_failed_requests());
        assert!(!platform.log_sent_data());
        assert!(!platform.log_response_status_text());
    }
}
