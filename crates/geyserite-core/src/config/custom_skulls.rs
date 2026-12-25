//! The old `custom-skulls.yml`, which is only read to turn it into custom mappings
//!
//! Ported from: org/geysermc/geyser/configuration/GeyserCustomSkullConfiguration.java

use serde::{Deserialize, Deserializer};

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct GeyserCustomSkullConfiguration {
    #[serde(deserialize_with = "list_or_nothing")]
    pub player_usernames: Vec<String>,
    #[serde(deserialize_with = "list_or_nothing")]
    pub player_uuids: Vec<String>,
    #[serde(deserialize_with = "list_or_nothing")]
    pub player_profiles: Vec<String>,
    #[serde(deserialize_with = "list_or_nothing")]
    pub skin_hashes: Vec<String>,
}

impl GeyserCustomSkullConfiguration {
    pub fn is_empty(&self) -> bool {
        self.player_usernames.is_empty()
            && self.player_uuids.is_empty()
            && self.player_profiles.is_empty()
            && self.skin_hashes.is_empty()
    }
}

/// The lists are there without entries in the file that was created by default
fn list_or_nothing<'de, D: Deserializer<'de>>(list: D) -> Result<Vec<String>, D::Error> {
    Ok(Option::deserialize(list)?.unwrap_or_default())
}
