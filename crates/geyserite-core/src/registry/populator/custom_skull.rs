//! Custom skull registry populator
//!
//! Ported from: org/geysermc/geyser/registry/populator/CustomSkullRegistryPopulator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/CustomSkullRegistryPopulator.java

use std::collections::HashMap;
use crate::registry::custom_types::CustomSkull;

/// Custom skull registry populator
///
/// Ported from: org/geysermc/geyser/registry/populator/CustomSkullRegistryPopulator.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/CustomSkullRegistryPopulator.java
pub struct CustomSkullRegistryPopulator;

impl CustomSkullRegistryPopulator {
    /// Validate a skin hash - must be hex characters only (a-f, A-F, 0-9)
    pub fn is_valid_skin_hash(skin_hash: &str) -> bool {
        !skin_hash.is_empty() && skin_hash.chars().all(|c| c.is_ascii_hexdigit())
    }

    /// Populate custom skulls from a list of skin hashes
    ///
    /// # Arguments
    /// * `skin_hashes` - List of skin texture hashes
    ///
    /// # Returns
    /// Map of skin hash to CustomSkull
    pub fn populate_from_hashes(skin_hashes: Vec<String>) -> HashMap<String, CustomSkull> {
        let mut skulls = HashMap::new();

        for skin_hash in skin_hashes {
            if !Self::is_valid_skin_hash(&skin_hash) {
                tracing::error!(
                    "Skin hash {} does not match required format ^[a-fA-F0-9]+$ and will not be added as a custom block.",
                    skin_hash
                );
                continue;
            }

            let skull = CustomSkull::new(&skin_hash);
            skulls.insert(skin_hash, skull);
        }

        if !skulls.is_empty() {
            tracing::info!("Registered {} custom skulls as custom blocks.", skulls.len());
        }

        skulls
    }

    /// Extract skin hash from a skin URL
    ///
    /// The skin URL format is typically:
    /// http://textures.minecraft.net/texture/<hash>
    pub fn extract_skin_hash_from_url(url: &str) -> Option<&str> {
        url.rsplit('/').next()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_skin_hash() {
        assert!(CustomSkullRegistryPopulator::is_valid_skin_hash("abc123"));
        assert!(CustomSkullRegistryPopulator::is_valid_skin_hash("ABC123DEF456"));
        assert!(CustomSkullRegistryPopulator::is_valid_skin_hash("0123456789abcdef"));
    }

    #[test]
    fn test_invalid_skin_hash() {
        assert!(!CustomSkullRegistryPopulator::is_valid_skin_hash("abc-123"));
        assert!(!CustomSkullRegistryPopulator::is_valid_skin_hash("abc 123"));
        assert!(!CustomSkullRegistryPopulator::is_valid_skin_hash("ghijkl"));
        assert!(!CustomSkullRegistryPopulator::is_valid_skin_hash(""));
    }

    #[test]
    fn test_extract_skin_hash() {
        let url = "http://textures.minecraft.net/texture/abc123def456";
        assert_eq!(
            CustomSkullRegistryPopulator::extract_skin_hash_from_url(url),
            Some("abc123def456")
        );
    }

    #[test]
    fn test_populate_from_hashes() {
        let hashes = vec![
            "abc123".to_string(),
            "invalid-hash".to_string(),
            "def456".to_string(),
        ];

        let skulls = CustomSkullRegistryPopulator::populate_from_hashes(hashes);

        assert_eq!(skulls.len(), 2);
        assert!(skulls.contains_key("abc123"));
        assert!(skulls.contains_key("def456"));
        assert!(!skulls.contains_key("invalid-hash"));
    }
}
