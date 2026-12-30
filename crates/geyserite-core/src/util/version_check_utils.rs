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
use crate::constants::{GEYSERITE_DOWNLOAD_LOCATION, NAME};
use crate::network::protocol::is_supported;
use crate::text::GREEN;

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
                        recipient().send_message(&message(&protocol.name));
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

/// Only in English: the text of Java promises an update. But the api knows what Geyser supports, and Geyserite may
/// follow later.
fn message(version: &str) -> String {
    format!(
        "{GREEN}Bedrock {version} is out, but this version of {NAME} doesn't support it. \
         Look for a newer one here: §9§n{GEYSERITE_DOWNLOAD_LOCATION}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_version_and_the_link() {
        assert_eq!(
            message("26.80"),
            "§aBedrock 26.80 is out, but this version of Geyserite doesn't support it. \
             Look for a newer one here: §9§nhttps://github.com/minekube/geyserite/releases/latest"
        );
    }
}
