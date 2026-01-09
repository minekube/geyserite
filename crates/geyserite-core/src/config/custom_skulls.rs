//! Custom skull configuration
//!
//! Ported from: org/geysermc/geyser/configuration/GeyserCustomSkullConfiguration.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/configuration/GeyserCustomSkullConfiguration.java

use serde::{Deserialize, Serialize};

/// Configuration for custom player skulls
///
/// Allows specifying player skulls by various identifiers
/// (usernames, UUIDs, profiles, or skin hashes) that should be
/// rendered as custom blocks in Bedrock Edition.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GeyserCustomSkullConfiguration {
    /// Player usernames whose skulls should be custom rendered
    #[serde(rename = "player-usernames")]
    pub player_usernames: Vec<String>,

    /// Player UUIDs whose skulls should be custom rendered
    #[serde(rename = "player-uuids")]
    pub player_uuids: Vec<String>,

    /// Player profile data (base64 encoded) for custom skulls
    #[serde(rename = "player-profiles")]
    pub player_profiles: Vec<String>,

    /// Skin texture hashes for custom skulls
    #[serde(rename = "skin-hashes")]
    pub skin_hashes: Vec<String>,
}

impl GeyserCustomSkullConfiguration {
    /// Creates a new empty configuration
    pub fn new() -> Self {
        Self::default()
    }

    /// Gets the list of player usernames
    pub fn player_usernames(&self) -> &[String] {
        &self.player_usernames
    }

    /// Gets the list of player UUIDs
    pub fn player_uuids(&self) -> &[String] {
        &self.player_uuids
    }

    /// Gets the list of player profiles
    pub fn player_profiles(&self) -> &[String] {
        &self.player_profiles
    }

    /// Gets the list of skin hashes
    pub fn player_skin_hashes(&self) -> &[String] {
        &self.skin_hashes
    }

    /// Returns true if there are any custom skulls configured
    pub fn is_empty(&self) -> bool {
        self.player_usernames.is_empty()
            && self.player_uuids.is_empty()
            && self.player_profiles.is_empty()
            && self.skin_hashes.is_empty()
    }

    /// Returns the total number of custom skull entries
    pub fn len(&self) -> usize {
        self.player_usernames.len()
            + self.player_uuids.len()
            + self.player_profiles.len()
            + self.skin_hashes.len()
    }
}

impl std::fmt::Display for GeyserCustomSkullConfiguration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "GeyserCustomSkullConfiguration{{playerUsernames={:?}, playerUUIDs={:?}, playerProfiles={:?}, skinHashes={:?}}}",
            self.player_usernames, self.player_uuids, self.player_profiles, self.skin_hashes
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_is_empty() {
        let config = GeyserCustomSkullConfiguration::default();
        assert!(config.is_empty());
        assert_eq!(config.len(), 0);
    }

    #[test]
    fn test_with_entries() {
        let config = GeyserCustomSkullConfiguration {
            player_usernames: vec!["Notch".to_string()],
            player_uuids: vec!["069a79f4-44e9-4726-a5be-fca90e38aaf5".to_string()],
            player_profiles: vec![],
            skin_hashes: vec![],
        };
        assert!(!config.is_empty());
        assert_eq!(config.len(), 2);
        assert_eq!(config.player_usernames(), &["Notch"]);
    }

    #[test]
    fn test_deserialize() {
        let json = r#"{
            "player-usernames": ["Notch"],
            "player-uuids": [],
            "player-profiles": [],
            "skin-hashes": []
        }"#;
        let config: GeyserCustomSkullConfiguration = serde_json::from_str(json).unwrap();
        assert_eq!(config.player_usernames(), &["Notch"]);
    }
}
