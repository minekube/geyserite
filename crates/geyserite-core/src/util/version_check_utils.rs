//! Tells when a newer Geyser is needed for a new version of Bedrock Edition.
//!
//! Ported from: org/geysermc/geyser/util/VersionCheckUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/VersionCheckUtils.java

use std::sync::Arc;

use parking_lot::Mutex;
use serde::Deserialize;
use tracing::error;

use super::{WebError, WebUtils};
use crate::command::GeyserCommandSource;
use crate::constants::GEYSER_DOWNLOAD_LOCATION;
use crate::network::protocol::is_supported;
use crate::text::{GeyserLocale, GREEN};

const URL: &str = "https://api.geysermc.org/v2/versions/geyser";

/// The newest protocol of Bedrock Edition, if this Geyser doesn't have it.
static LATEST_BEDROCK_RELEASE: Mutex<Option<i32>> = Mutex::new(None);

#[derive(Deserialize)]
struct Versions {
    bedrock: Bedrock,
}

#[derive(Deserialize)]
struct Bedrock {
    protocol: Protocol,
}

#[derive(Deserialize)]
struct Protocol {
    id: i32,
    name: String,
}

pub struct VersionCheckUtils;

impl VersionCheckUtils {
    /// Looks for a newer version, and tells the recipient if there is one.
    pub fn check_for_geyser_update(recipient: impl FnOnce() -> Arc<dyn GeyserCommandSource> + Send + 'static) {
        tokio::spawn(async move {
            match WebUtils::get_json::<Versions>(URL).await {
                Ok(Versions { bedrock: Bedrock { protocol } }) => {
                    let missing = !is_supported(protocol.id);
                    *LATEST_BEDROCK_RELEASE.lock() = missing.then_some(protocol.id);
                    if missing {
                        let source = recipient();
                        source.send_message(&message(&source.locale(), &protocol.name));
                    }
                }
                Err(WebError::Connection(_)) => {
                    error!("Unable to resolve Geyser api! Cannot check for Geyser updates.");
                }
                Err(problem) => error!("Error whilst checking for Geyser update! {problem}"),
            }
        });
    }

    /// The newest protocol of Bedrock Edition, if this Geyser is known not to have it.
    pub fn latest_bedrock_release() -> Option<i32> {
        *LATEST_BEDROCK_RELEASE.lock()
    }
}

fn message(locale: &str, version: &str) -> String {
    let link = format!("§9§n{GEYSER_DOWNLOAD_LOCATION}§r{GREEN}");
    let text = GeyserLocale::get_player_locale_string("geyser.version.new", locale, &[version, &link]);
    format!("{GREEN}{text}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_version_and_the_link() {
        let text = message("en_US", "26.60");
        assert!(text.starts_with(GREEN) && text.contains("26.60"), "{text}");
        assert!(text.contains("§9§nhttps://geysermc.org/download"), "{text}");
    }
}
