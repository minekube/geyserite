//! Skin provider for fetching skins from various sources
//!
//! Ported from: org/geysermc/geyser/skin/SkinProvider.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/skin/SkinProvider.java
//!
//! This module handles fetching skin data from:
//! - Mojang API (by UUID)
//! - Mojang API (by username)
//! - Base64-encoded texture properties

use std::collections::HashMap;
use std::sync::Arc;
use parking_lot::RwLock;
use uuid::Uuid;

use super::texture::{parse_texture_property, SkinError};

/// Skin profile containing texture URLs and metadata
#[derive(Debug, Clone)]
pub struct SkinProfile {
    /// Player UUID
    pub uuid: Uuid,
    /// Player username
    pub username: String,
    /// Skin texture URL
    pub skin_url: Option<String>,
    /// Whether this is a slim (Alex) model
    pub slim: bool,
    /// Cape texture URL
    pub cape_url: Option<String>,
    /// Raw texture property (base64)
    pub texture_property: Option<String>,
}

impl SkinProfile {
    /// Create a new empty profile
    pub fn new(uuid: Uuid, username: String) -> Self {
        Self {
            uuid,
            username,
            skin_url: None,
            slim: false,
            cape_url: None,
            texture_property: None,
        }
    }

    /// Create profile from texture property
    pub fn from_texture_property(
        uuid: Uuid,
        username: String,
        texture_b64: &str,
    ) -> Result<Self, SkinError> {
        let parsed = parse_texture_property(texture_b64)?;

        Ok(Self {
            uuid,
            username,
            skin_url: parsed.skin_url,
            slim: parsed.slim,
            cape_url: parsed.cape_url,
            texture_property: Some(texture_b64.to_string()),
        })
    }

    /// Check if this profile has a skin
    pub fn has_skin(&self) -> bool {
        self.skin_url.is_some()
    }

    /// Check if this profile has a cape
    pub fn has_cape(&self) -> bool {
        self.cape_url.is_some()
    }
}

/// Skin provider for fetching and caching skin profiles
pub struct SkinProvider {
    /// Cache of resolved profiles by UUID
    profiles_by_uuid: RwLock<HashMap<Uuid, SkinProfile>>,
    /// Cache of UUID to username mappings
    uuid_to_username: RwLock<HashMap<Uuid, String>>,
    /// Cache of username to UUID mappings
    username_to_uuid: RwLock<HashMap<String, Uuid>>,
}

impl SkinProvider {
    /// Create a new skin provider
    pub fn new() -> Self {
        Self {
            profiles_by_uuid: RwLock::new(HashMap::new()),
            uuid_to_username: RwLock::new(HashMap::new()),
            username_to_uuid: RwLock::new(HashMap::new()),
        }
    }

    /// Get a cached profile by UUID
    pub fn get_profile(&self, uuid: &Uuid) -> Option<SkinProfile> {
        self.profiles_by_uuid.read().get(uuid).cloned()
    }

    /// Cache a profile
    pub fn cache_profile(&self, profile: SkinProfile) {
        let uuid = profile.uuid;
        let username = profile.username.clone();

        self.uuid_to_username.write().insert(uuid, username.clone());
        self.username_to_uuid.write().insert(username.to_lowercase(), uuid);
        self.profiles_by_uuid.write().insert(uuid, profile);
    }

    /// Get UUID from cached username (case-insensitive)
    pub fn get_uuid_for_username(&self, username: &str) -> Option<Uuid> {
        self.username_to_uuid.read().get(&username.to_lowercase()).copied()
    }

    /// Get username from cached UUID
    pub fn get_username_for_uuid(&self, uuid: &Uuid) -> Option<String> {
        self.uuid_to_username.read().get(uuid).cloned()
    }

    /// Parse profile from NBT profile data (from player heads/skulls)
    ///
    /// The profile compound contains:
    /// - id: int[] (UUID as 4 ints)
    /// - name: string (username)
    /// - properties: list of {name, value, signature}
    pub fn parse_profile_from_nbt(
        &self,
        profile_nbt: &HashMap<String, nbtx::Value>,
    ) -> Option<SkinProfile> {
        // Extract UUID from int array
        let uuid = if let Some(nbtx::Value::IntArray(arr)) = profile_nbt.get("id") {
            if arr.len() == 4 {
                // UUID stored as [msb-hi, msb-lo, lsb-hi, lsb-lo]
                let msb = ((arr[0] as i64) << 32) | ((arr[1] as i64) & 0xFFFFFFFF);
                let lsb = ((arr[2] as i64) << 32) | ((arr[3] as i64) & 0xFFFFFFFF);
                Some(Uuid::from_u64_pair(msb as u64, lsb as u64))
            } else {
                None
            }
        } else {
            None
        }?;

        // Extract username
        let username = if let Some(nbtx::Value::String(name)) = profile_nbt.get("name") {
            name.clone()
        } else {
            String::new()
        };

        // Extract texture property from properties list
        let texture_b64 = if let Some(nbtx::Value::List(props)) = profile_nbt.get("properties") {
            let mut texture = None;
            for prop in props {
                if let nbtx::Value::Compound(prop_map) = prop {
                    if let Some(nbtx::Value::String(name)) = prop_map.get("name") {
                        if name == "textures" {
                            if let Some(nbtx::Value::String(value)) = prop_map.get("value") {
                                texture = Some(value.clone());
                                break;
                            }
                        }
                    }
                }
            }
            texture
        } else {
            None
        };

        // Build profile
        if let Some(tex) = texture_b64 {
            match SkinProfile::from_texture_property(uuid, username, &tex) {
                Ok(profile) => {
                    self.cache_profile(profile.clone());
                    Some(profile)
                }
                Err(_) => None,
            }
        } else {
            // Create profile without texture info
            let profile = SkinProfile::new(uuid, username);
            self.cache_profile(profile.clone());
            Some(profile)
        }
    }

    /// Clear all cached data
    pub fn clear(&self) {
        self.profiles_by_uuid.write().clear();
        self.uuid_to_username.write().clear();
        self.username_to_uuid.write().clear();
    }
}

impl Default for SkinProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_skin_profile_new() {
        let uuid = Uuid::new_v4();
        let profile = SkinProfile::new(uuid, "TestPlayer".to_string());

        assert_eq!(profile.uuid, uuid);
        assert_eq!(profile.username, "TestPlayer");
        assert!(!profile.has_skin());
        assert!(!profile.has_cape());
    }

    #[test]
    fn test_skin_provider_cache() {
        let provider = SkinProvider::new();
        let uuid = Uuid::new_v4();
        let profile = SkinProfile::new(uuid, "TestPlayer".to_string());

        provider.cache_profile(profile.clone());

        // Should be retrievable by UUID
        let cached = provider.get_profile(&uuid);
        assert!(cached.is_some());
        assert_eq!(cached.unwrap().username, "TestPlayer");

        // Should be retrievable by username
        let cached_uuid = provider.get_uuid_for_username("testplayer");
        assert_eq!(cached_uuid, Some(uuid));

        // Case insensitive
        let cached_uuid = provider.get_uuid_for_username("TESTPLAYER");
        assert_eq!(cached_uuid, Some(uuid));
    }

    #[test]
    fn test_skin_provider_clear() {
        let provider = SkinProvider::new();
        let uuid = Uuid::new_v4();
        let profile = SkinProfile::new(uuid, "TestPlayer".to_string());

        provider.cache_profile(profile);
        assert!(provider.get_profile(&uuid).is_some());

        provider.clear();
        assert!(provider.get_profile(&uuid).is_none());
    }
}
