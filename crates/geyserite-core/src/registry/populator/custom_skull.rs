//! Custom skull registry populator
//!
//! Ported from: org/geysermc/geyser/registry/populator/CustomSkullRegistryPopulator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/CustomSkullRegistryPopulator.java
//!
//! # Implementation Status: declared, compiled, exported - but never called (audited, not fixed)
//!
//! Java's `CustomSkullRegistryPopulator.populate()` takes no arguments and does real
//! orchestration: checks `config().gameplay().enableCustomContent()`, loads
//! `custom-skulls.yml` (`GeyserCustomSkullConfiguration`), fires `GeyserDefineCustomSkullsEvent`
//! so extensions can register more skulls, resolves usernames/UUIDs to skin hashes via
//! `SkinProvider`'s async Mojang API calls, validates each hash, caches the skin into a resource
//! pack via `SkullResourcePackManager.cacheSkullSkin()`, and registers into
//! `BlockRegistries.CUSTOM_SKULLS`. None of that orchestration is ported here. This file only
//! contains three leaf helpers (`is_valid_skin_hash`, `populate_from_hashes`,
//! `extract_skin_hash_from_url`) and is never called from `registries.rs`, `registry::block`, or
//! anywhere else in the workspace - real custom skulls are not sent to Bedrock clients today.
//!
//! ## Corrected dependency assessment
//!
//! Contrary to what a "needs the full API" framing might suggest, most of the supporting
//! infrastructure the real `populate()` needs already exists and is wired elsewhere:
//! `skin::provider` (`SkinProvider`), `config::custom_skulls`
//! (`GeyserCustomSkullConfiguration`), `event::lifecycle::define_custom_skulls`
//! (`GeyserDefineCustomSkullsEvent`, wired into the real event bus), and `geyser_impl.rs`
//! already has config plumbing referencing custom-content gameplay settings.
//!
//! The real, still-missing blocker is `pack::skull_resource_pack_manager::SkullResourcePackManager`:
//! its own module doc comment says the feature is "deferred until" an image-processing crate is
//! available - but the `image` crate is *already* a workspace dependency (used by
//! `skin::provider`/`skin::texture`), so that specific claim is also now stale. What's actually
//! missing there is Java's `cacheSkullSkin(hash)` behavior itself: downloading/reprocessing the
//! skin texture into the 48x16 skull-attachable format and generating the `.mcpack` resource
//! pack (manifest.json, terrain_texture.json, attachables) - the current Rust
//! `SkullResourcePackManager` has a different, incompatible instance-based API
//! (`register_skull(id, hash, url)` / `generate_pack()`) that always returns
//! `Err("... requires image processing support")`, i.e. it doesn't actually do this yet either.
//!
//! Wiring `CustomSkullRegistryPopulator::populate()` for real behavioral parity would mean
//! porting `SkullResourcePackManager::cacheSkullSkin` (image processing + `.mcpack` generation +
//! its resource-file templates) first, plus the config-load/event-fire/async-resolve
//! orchestration above - a multi-subsystem task spanning `pack::`, `skin::`, `config::`, and
//! `event::`, not just `registry::populator::`. Out of scope for a `registry/loader` +
//! `registry/populator` audit pass; left declared and uncalled rather than forced.
//!
//! ## Geyser@5da8f379b: custom-skulls.yml deprecated in favor of JSON mappings (still blocked)
//!
//! Geyser@5da8f379b added a `MappingsType.SKULLS`/`SkullMappingsReader_v1` pair (a
//! `custom_mappings/*.json` `"skulls"` section keyed by `username`/`uuid`/`profile`/`skin_hash`,
//! read the same way `MappingsType.ITEMS` already is), plus one-time migration in `populate()`
//! that converts a legacy `custom-skulls.yml` into `custom_mappings/migrated-custom-skulls.json`
//! and deletes the old file. `GeyserCustomSkullConfiguration` (the config this port's
//! `config::custom_skulls` already ports) is marked `@Deprecated` but otherwise unchanged - the
//! new mappings-reader path is additive, feeding the same in-memory `usernames`/`uuids`/
//! `profiles`/`skinHashes` lists `populate()` already built from the YAML config and the
//! `GeyserDefineCustomSkullsEvent` fire.
//!
//! Not ported here: doing so would add a JSON reader and one-time migration step with no live
//! caller, since `populate()` itself remains unwired pending `SkullResourcePackManager` above -
//! this diff doesn't change that blocker, it only adds a second, still-unreachable input path
//! alongside the first. Port `MappingsType.SKULLS`/`SkullMappingsReader_v1`/the migration helper
//! together with the rest of `populate()`'s orchestration once `cacheSkullSkin` lands.
//!
//! ## Note: `extract_skin_hash_from_url` does not correspond to real Java logic
//!
//! Java's skin-hash resolution (`getSkinHash`/`loadHashFromJson`) always goes through a base64
//! -encoded `GameProfile` texture payload and reads `skin.getHash()` from the decoded JSON - there
//! is no URL-suffix-splitting step anywhere in the real implementation. This function appears to
//! be invented rather than ported; do not treat it as a faithful port of any specific Java method
//! if this file is picked up for real implementation later.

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
