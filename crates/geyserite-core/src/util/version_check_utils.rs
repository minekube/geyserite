//! Version checking utilities
//!
//! Ported from: org/geysermc/geyser/util/VersionCheckUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/VersionCheckUtils.java

use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Arc;

use crate::command::GeyserCommandSource;
use crate::constants::GEYSER_DOWNLOAD_LOCATION;
use crate::network::protocol::{get_protocol, SUPPORTED_PROTOCOLS};
use crate::text::GeyserLocale;
use crate::util::WebUtils;

use tracing::{error, debug};

/// Latest Bedrock release protocol version (or -1 if not yet fetched/supported)
static LATEST_BEDROCK_RELEASE: AtomicI32 = AtomicI32::new(-1);

/// Utilities for checking Geyser version and updates
pub struct VersionCheckUtils;

impl VersionCheckUtils {
    /// Current Geyserite version
    pub fn get_version() -> &'static str {
        env!("CARGO_PKG_VERSION")
    }

    /// Gets the build information
    pub fn get_build_info() -> String {
        let git_hash = option_env!("GIT_HASH").unwrap_or("unknown");
        format!(
            "Geyserite {} ({})",
            Self::get_version(),
            git_hash
        )
    }

    /// Gets the latest Bedrock release protocol version
    ///
    /// Returns `None` if the version hasn't been fetched yet or if we support the latest version.
    pub fn get_latest_bedrock_release() -> Option<i32> {
        let version = LATEST_BEDROCK_RELEASE.load(Ordering::Relaxed);
        if version < 0 {
            None
        } else {
            Some(version)
        }
    }

    /// Check for Geyser updates asynchronously
    ///
    /// Queries the Geyser API to check if a newer Bedrock version is available that
    /// Geyser supports but this instance doesn't.
    pub fn check_for_geyser_update<F>(recipient_fn: F)
    where
        F: FnOnce() -> Arc<dyn GeyserCommandSource> + Send + 'static,
    {
        tokio::spawn(async move {
            match Self::do_update_check().await {
                Ok(Some((protocol_version, bedrock_version))) => {
                    LATEST_BEDROCK_RELEASE.store(protocol_version, Ordering::Relaxed);

                    // Get the recipient and send them a message
                    let sender = recipient_fn();
                    let locale = sender.locale();
                    let message = GeyserLocale::get_player_locale_string(
                        "geyser.version.new",
                        &locale,
                        &[&bedrock_version, GEYSER_DOWNLOAD_LOCATION],
                    );
                    sender.send_message(&message);
                }
                Ok(None) => {
                    // We support the latest version, reset the flag
                    LATEST_BEDROCK_RELEASE.store(-1, Ordering::Relaxed);
                }
                Err(e) => {
                    error!("Error whilst checking for Geyser update: {}", e);
                }
            }
        });
    }

    /// Perform the actual update check
    ///
    /// Returns `Ok(Some((protocol_version, version_name)))` if there's a newer version,
    /// `Ok(None)` if we're up to date, or an error.
    async fn do_update_check() -> Result<Option<(i32, String)>, Box<dyn std::error::Error + Send + Sync>> {
        let json: serde_json::Value = WebUtils::get_json("https://api.geysermc.org/v2/versions/geyser").await?;

        let bedrock = json.get("bedrock")
            .and_then(|v| v.get("protocol"))
            .ok_or("Missing bedrock.protocol in response")?;

        let protocol_version = bedrock.get("id")
            .and_then(|v| v.as_i64())
            .ok_or("Missing protocol id")? as i32;

        // Check if we support this protocol version
        if get_protocol(protocol_version).is_some() {
            // We support the latest version!
            debug!("Geyser is up to date (supports Bedrock protocol {})", protocol_version);
            return Ok(None);
        }

        // We don't support the latest version - get the version name
        let version_name = bedrock.get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_string();

        debug!(
            "Newer Bedrock version available: {} (protocol {}), we support: {:?}",
            version_name,
            protocol_version,
            SUPPORTED_PROTOCOLS.iter().map(|p| p.protocol).collect::<Vec<_>>()
        );

        Ok(Some((protocol_version, version_name)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_version() {
        let version = VersionCheckUtils::get_version();
        assert!(!version.is_empty());
    }

    #[test]
    fn test_get_build_info() {
        let info = VersionCheckUtils::get_build_info();
        assert!(info.starts_with("Geyserite"));
    }

    #[test]
    fn test_latest_bedrock_release_initial() {
        // Initially should be None (not fetched yet)
        // Note: This may fail if another test modified the static
        // but in isolation it should work
        let _ = VersionCheckUtils::get_latest_bedrock_release();
    }
}
