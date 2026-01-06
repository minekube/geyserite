//! Skin manager for handling skin uploads and conversions
//!
//! Ported from: org/geysermc/geyser/skin/SkinManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/skin/SkinManager.java
//!
//! This module handles:
//! - Converting Bedrock skins to Java format
//! - Uploading skins to texture servers
//! - Managing the skin upload lifecycle

use std::sync::Arc;
use parking_lot::RwLock;
use uuid::Uuid;

use super::cache::SkullCache;
use super::provider::{SkinProvider, SkinProfile};
use super::texture::{SkinTexture, SkinError, convert_bedrock_skin_to_java};
use crate::auth::ClientData;

/// Result of a skin upload operation
#[derive(Debug, Clone)]
pub struct SkinUploadResult {
    /// The generated texture URL
    pub texture_url: Option<String>,
    /// Whether the upload was successful
    pub success: bool,
    /// Error message if upload failed
    pub error: Option<String>,
}

impl SkinUploadResult {
    /// Create a successful upload result
    pub fn success(url: String) -> Self {
        Self {
            texture_url: Some(url),
            success: true,
            error: None,
        }
    }

    /// Create a failed upload result
    pub fn failure(error: String) -> Self {
        Self {
            texture_url: None,
            success: false,
            error: Some(error),
        }
    }

    /// Create a result for when upload is not needed
    pub fn not_needed() -> Self {
        Self {
            texture_url: None,
            success: true,
            error: None,
        }
    }
}

/// Skin manager for handling skin operations
pub struct SkinManager {
    /// Skin provider for fetching/caching profiles
    provider: Arc<SkinProvider>,
    /// Skull cache for block skins
    skull_cache: Arc<SkullCache>,
    /// Whether skin uploads are enabled
    uploads_enabled: bool,
}

impl SkinManager {
    /// Create a new skin manager
    pub fn new() -> Self {
        Self {
            provider: Arc::new(SkinProvider::new()),
            skull_cache: Arc::new(SkullCache::new()),
            uploads_enabled: true, // Default to enabled
        }
    }

    /// Create with custom provider and cache
    pub fn with_components(provider: Arc<SkinProvider>, skull_cache: Arc<SkullCache>) -> Self {
        Self {
            provider,
            skull_cache,
            uploads_enabled: true,
        }
    }

    /// Get the skin provider
    pub fn provider(&self) -> &Arc<SkinProvider> {
        &self.provider
    }

    /// Get the skull cache
    pub fn skull_cache(&self) -> &Arc<SkullCache> {
        &self.skull_cache
    }

    /// Set whether uploads are enabled
    pub fn set_uploads_enabled(&mut self, enabled: bool) {
        self.uploads_enabled = enabled;
    }

    /// Convert Bedrock client data skin to Java format
    ///
    /// This extracts the skin data from ClientData and converts it to
    /// a SkinTexture that can be uploaded or cached.
    pub fn convert_client_skin(&self, client_data: &ClientData) -> Result<SkinTexture, SkinError> {
        let skin = &client_data.skin;

        if skin.skin_data.is_empty() {
            return Err(SkinError::InvalidSize);
        }

        convert_bedrock_skin_to_java(
            &skin.skin_data,
            skin.skin_image_width,
            skin.skin_image_height,
            &skin.arm_size,
        )
    }

    /// Handle a player joining with their Bedrock skin
    ///
    /// This should be called when a player joins to process their skin.
    /// The skin will be converted and optionally uploaded.
    pub fn handle_player_join(
        &self,
        uuid: Uuid,
        username: &str,
        client_data: &ClientData,
    ) -> SkinUploadResult {
        // Try to convert the skin
        let skin_texture = match self.convert_client_skin(client_data) {
            Ok(skin) => skin,
            Err(e) => {
                tracing::warn!("Failed to convert skin for {}: {}", username, e);
                return SkinUploadResult::failure(format!("Skin conversion failed: {}", e));
            }
        };

        // Create a basic profile (will be enhanced when upload is implemented)
        let profile = SkinProfile::new(uuid, username.to_string());
        self.provider.cache_profile(profile);

        tracing::debug!(
            "Processed skin for {} ({}x{}, slim: {})",
            username,
            skin_texture.width,
            skin_texture.height,
            skin_texture.slim
        );

        // TODO: Implement actual skin upload to a texture server
        // For now, just return success without a URL
        // In full implementation, this would:
        // 1. Encode skin as PNG
        // 2. Upload to MineSkin or similar service
        // 3. Return the texture URL

        SkinUploadResult::not_needed()
    }

    /// Resolve a skin profile from NBT data (for skulls)
    ///
    /// This parses the profile from skull NBT and returns the skin profile.
    pub fn resolve_skull_profile(
        &self,
        profile_nbt: &std::collections::HashMap<String, nbtx::Value>,
    ) -> Option<SkinProfile> {
        self.provider.parse_profile_from_nbt(profile_nbt)
    }

    /// Get a cached profile by UUID
    pub fn get_cached_profile(&self, uuid: &Uuid) -> Option<SkinProfile> {
        self.provider.get_profile(uuid)
    }

    /// Clear all cached data
    pub fn clear(&self) {
        self.provider.clear();
        self.skull_cache.clear();
    }
}

impl Default for SkinManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::{SkinData, DeviceOS, InputMode, UIProfile};

    fn create_test_client_data() -> ClientData {
        // Create minimal valid skin data (64x64)
        let skin_data = vec![128u8; 64 * 64 * 4];

        ClientData {
            device_os: DeviceOS::Win10,
            device_model: "Test".to_string(),
            device_id: "test-id".to_string(),
            game_version: "1.21.0".to_string(),
            language_code: "en_US".to_string(),
            current_input_mode: InputMode::Keyboard,
            default_input_mode: InputMode::Keyboard,
            ui_profile: UIProfile::Classic,
            gui_scale: 0,
            skin: SkinData {
                skin_id: "test-skin".to_string(),
                skin_data,
                skin_image_width: 64,
                skin_image_height: 64,
                arm_size: "wide".to_string(),
                ..Default::default()
            },
            server_address: String::new(),
            self_signed_id: String::new(),
            compatible_with_client_side_chunk_gen: false,
        }
    }

    #[test]
    fn test_skin_manager_creation() {
        let manager = SkinManager::new();
        assert!(manager.provider().get_profile(&Uuid::new_v4()).is_none());
    }

    #[test]
    fn test_convert_client_skin() {
        let manager = SkinManager::new();
        let client_data = create_test_client_data();

        let result = manager.convert_client_skin(&client_data);
        assert!(result.is_ok());

        let skin = result.unwrap();
        assert_eq!(skin.width, 64);
        assert_eq!(skin.height, 64);
        assert!(!skin.slim);
    }

    #[test]
    fn test_convert_slim_skin() {
        let manager = SkinManager::new();
        let mut client_data = create_test_client_data();
        client_data.skin.arm_size = "slim".to_string();

        let result = manager.convert_client_skin(&client_data);
        assert!(result.is_ok());
        assert!(result.unwrap().slim);
    }

    #[test]
    fn test_handle_player_join() {
        let manager = SkinManager::new();
        let client_data = create_test_client_data();
        let uuid = Uuid::new_v4();

        let result = manager.handle_player_join(uuid, "TestPlayer", &client_data);
        assert!(result.success);

        // Profile should be cached
        let cached = manager.get_cached_profile(&uuid);
        assert!(cached.is_some());
        assert_eq!(cached.unwrap().username, "TestPlayer");
    }

    #[test]
    fn test_invalid_skin_data() {
        let manager = SkinManager::new();
        let mut client_data = create_test_client_data();
        client_data.skin.skin_data = vec![]; // Empty = invalid

        let result = manager.convert_client_skin(&client_data);
        assert!(result.is_err());
    }

    #[test]
    fn test_clear_cache() {
        let manager = SkinManager::new();
        let uuid = Uuid::new_v4();

        // Add some data
        manager.provider.cache_profile(SkinProfile::new(uuid, "Test".to_string()));
        assert!(manager.get_cached_profile(&uuid).is_some());

        // Clear
        manager.clear();
        assert!(manager.get_cached_profile(&uuid).is_none());
    }
}
