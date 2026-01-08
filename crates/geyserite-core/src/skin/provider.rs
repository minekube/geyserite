//! Skin provider and caching
//!
//! Ported from: org/geysermc/geyser/skin/SkinProvider.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/skin/SkinProvider.java
//!
//! Handles downloading, caching, and processing of player skins and capes.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::RwLock;
use uuid::Uuid;

use super::provided::ProvidedSkins;
use super::types::{Cape, GameProfileData, Skin, SkinAndCape, SkinData, SkinGeometry};

/// Time to cache skins/capes before expiring (1 hour)
const CACHE_DURATION: Duration = Duration::from_secs(3600);

/// Empty skin (pink/black checkerboard pattern)
fn create_empty_skin() -> Skin {
    // Generate 64x64 pink/black checkerboard pattern (emergency fallback)
    const PINK: u32 = 0xFFF800F8;
    const BLACK: u32 = 0xFF000000;

    let mut data = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64 {
        for x in 0..64 {
            let color = if y >= 32 {
                if x >= 32 { PINK } else { BLACK }
            } else {
                if x >= 32 { BLACK } else { PINK }
            };
            // RGBA format
            data.push(((color >> 16) & 0xFF) as u8); // R
            data.push(((color >> 8) & 0xFF) as u8);  // G
            data.push((color & 0xFF) as u8);         // B
            data.push(((color >> 24) & 0xFF) as u8); // A
        }
    }

    Skin::with_failed("geysermc:empty", data, true)
}

/// Empty cape (no cape)
fn create_empty_cape() -> Cape {
    Cape::with_failed("", "no-cape", Vec::new(), true)
}

/// Cached entry with expiration
struct CacheEntry<T> {
    value: T,
    expires: Instant,
}

impl<T: Clone> CacheEntry<T> {
    fn new(value: T) -> Self {
        Self {
            value,
            expires: Instant::now() + CACHE_DURATION,
        }
    }

    fn is_expired(&self) -> bool {
        Instant::now() > self.expires
    }
}

/// Skin provider with caching
///
/// Manages downloading and caching of player skins and capes.
pub struct SkinProvider {
    /// Cached Java skins by texture URL
    java_skins: RwLock<HashMap<String, CacheEntry<Skin>>>,
    /// Cached Java capes by texture URL
    java_capes: RwLock<HashMap<String, CacheEntry<Cape>>>,
    /// Cached Bedrock skins by skin ID
    bedrock_skins: RwLock<HashMap<String, CacheEntry<Skin>>>,
    /// Cached Bedrock capes by cape ID
    bedrock_capes: RwLock<HashMap<String, CacheEntry<Cape>>>,
    /// Cached geometry by player UUID
    cached_geometry: RwLock<HashMap<Uuid, SkinGeometry>>,
    /// Empty skin singleton
    empty_skin: Skin,
    /// Empty cape singleton
    empty_cape: Cape,
}

impl SkinProvider {
    /// Create a new skin provider
    pub fn new() -> Self {
        Self {
            java_skins: RwLock::new(HashMap::new()),
            java_capes: RwLock::new(HashMap::new()),
            bedrock_skins: RwLock::new(HashMap::new()),
            bedrock_capes: RwLock::new(HashMap::new()),
            cached_geometry: RwLock::new(HashMap::new()),
            empty_skin: create_empty_skin(),
            empty_cape: create_empty_cape(),
        }
    }

    /// Get the empty/fallback skin
    pub fn empty_skin(&self) -> &Skin {
        &self.empty_skin
    }

    /// Get the empty/fallback cape
    pub fn empty_cape(&self) -> &Cape {
        &self.empty_cape
    }

    /// Get cached Java skin by texture URL
    pub fn get_cached_skin(&self, skin_url: &str) -> Option<Skin> {
        let cache = self.java_skins.read();
        cache.get(skin_url).and_then(|entry| {
            if entry.is_expired() {
                None
            } else {
                Some(entry.value.clone())
            }
        })
    }

    /// Get cached Java cape by texture URL
    pub fn get_cached_cape(&self, cape_url: &str) -> Option<Cape> {
        let cache = self.java_capes.read();
        cache.get(cape_url).and_then(|entry| {
            if entry.is_expired() {
                None
            } else {
                Some(entry.value.clone())
            }
        })
    }

    /// Store a Java skin in cache
    pub fn cache_java_skin(&self, texture_url: String, skin: Skin) {
        let mut cache = self.java_skins.write();
        cache.insert(texture_url, CacheEntry::new(skin));
    }

    /// Store a Java cape in cache
    pub fn cache_java_cape(&self, texture_url: String, cape: Cape) {
        let mut cache = self.java_capes.write();
        cache.insert(texture_url, CacheEntry::new(cape));
    }

    /// Store a Bedrock skin in cache
    pub fn store_bedrock_skin(&self, skin_id: String, skin_data: Vec<u8>) {
        let skin = Skin::new(&skin_id, skin_data);
        let mut cache = self.bedrock_skins.write();
        cache.insert(skin_id, CacheEntry::new(skin));
    }

    /// Store a Bedrock cape in cache
    pub fn store_bedrock_cape(&self, cape_id: String, cape_data: Vec<u8>) {
        let cape = Cape::new(&cape_id, &cape_id, cape_data);
        let mut cache = self.bedrock_capes.write();
        cache.insert(cape_id, CacheEntry::new(cape));
    }

    /// Store Bedrock geometry for a player
    pub fn store_bedrock_geometry(&self, player_uuid: Uuid, geometry_name: Vec<u8>, geometry_data: Vec<u8>) {
        let geometry = SkinGeometry::new(
            String::from_utf8_lossy(&geometry_name).to_string(),
            String::from_utf8_lossy(&geometry_data).to_string(),
        );
        let mut cache = self.cached_geometry.write();
        cache.insert(player_uuid, geometry);
    }

    /// Get cached Bedrock skin by skin ID
    pub fn get_bedrock_skin(&self, skin_id: &str) -> Option<Skin> {
        let cache = self.bedrock_skins.read();
        cache.get(skin_id).and_then(|entry| {
            if entry.is_expired() {
                None
            } else {
                Some(entry.value.clone())
            }
        })
    }

    /// Get cached Bedrock cape by cape ID
    pub fn get_bedrock_cape(&self, cape_id: &str) -> Option<Cape> {
        let cache = self.bedrock_capes.read();
        cache.get(cape_id).and_then(|entry| {
            if entry.is_expired() {
                None
            } else {
                Some(entry.value.clone())
            }
        })
    }

    /// Get cached geometry for a player
    pub fn get_geometry(&self, player_uuid: &Uuid) -> Option<SkinGeometry> {
        self.cached_geometry.read().get(player_uuid).cloned()
    }

    /// Determine fallback skin data for a player when skin loading fails
    ///
    /// Checks if player is a Bedrock player and uses their cached skin,
    /// otherwise falls back to default provided skins.
    pub fn determine_fallback_skin_data(&self, uuid: Uuid, bedrock_session_data: Option<BedrockSkinInfo>) -> SkinData {
        let mut skin: Option<Skin> = None;
        let mut cape: Option<Cape> = None;
        let mut geometry = SkinGeometry::wide();

        // If we have Bedrock session data, try to use that player's cached skin
        if let Some(bedrock_data) = bedrock_session_data {
            skin = self.get_bedrock_skin(&bedrock_data.skin_id);
            cape = self.get_bedrock_cape(&bedrock_data.cape_id);
            if let Some(geo) = self.get_geometry(&uuid) {
                geometry = geo;
            }
        }

        // Fall back to default provided skin
        if skin.is_none() {
            let provided = ProvidedSkins::get_default_skin(uuid);
            skin = Some(provided.skin.clone());
            geometry = if provided.is_slim {
                SkinGeometry::slim()
            } else {
                SkinGeometry::wide()
            };
        }

        SkinData::new(
            skin.unwrap_or_else(|| self.empty_skin.clone()),
            cape.unwrap_or_else(|| self.empty_cape.clone()),
            geometry,
        )
    }

    /// Request skin data for a player entity
    ///
    /// If textures property is available, downloads the skin/cape.
    /// Otherwise falls back to default skins.
    pub async fn request_skin_data(
        &self,
        uuid: Uuid,
        textures_property: Option<&str>,
        bedrock_session_data: Option<BedrockSkinInfo>,
    ) -> SkinData {
        // Try to parse game profile data
        let profile_data = textures_property.and_then(GameProfileData::from_textures_property);

        match profile_data {
            Some(data) => {
                // Request skin and cape
                let skin_and_cape = self.request_skin_and_cape(uuid, &data.skin_url, data.cape_url.as_deref()).await;

                let skin = skin_and_cape.skin;
                let mut cape = skin_and_cape.cape;
                let geometry = if data.is_alex {
                    SkinGeometry::slim()
                } else {
                    SkinGeometry::wide()
                };

                // If cape failed and player might be Bedrock, try their cached cape
                if cape.failed {
                    if let Some(ref bedrock_data) = bedrock_session_data {
                        if let Some(bedrock_cape) = self.get_bedrock_cape(&bedrock_data.cape_id) {
                            cape = bedrock_cape;
                        }
                    }
                }

                SkinData::new(skin, cape, geometry)
            }
            None => {
                // No textures property, use fallback
                self.determine_fallback_skin_data(uuid, bedrock_session_data)
            }
        }
    }

    /// Request skin and cape from URLs
    async fn request_skin_and_cape(
        &self,
        player_uuid: Uuid,
        skin_url: &str,
        cape_url: Option<&str>,
    ) -> SkinAndCape {
        let skin = self.request_skin(player_uuid, skin_url).await;
        let cape = match cape_url {
            Some(url) => self.request_cape(url).await,
            None => self.empty_cape.clone(),
        };

        SkinAndCape::new(skin, cape)
    }

    /// Request a skin from URL (with caching)
    async fn request_skin(&self, _player_uuid: Uuid, texture_url: &str) -> Skin {
        if texture_url.is_empty() {
            return self.empty_skin.clone();
        }

        // Check cache first
        if let Some(cached) = self.get_cached_skin(texture_url) {
            return cached;
        }

        // Download skin
        match self.download_skin(texture_url).await {
            Ok(skin) => {
                self.cache_java_skin(texture_url.to_string(), skin.clone());
                skin
            }
            Err(e) => {
                tracing::debug!("Failed to download skin from {}: {}", texture_url, e);
                self.empty_skin.clone()
            }
        }
    }

    /// Request a cape from URL (with caching)
    async fn request_cape(&self, texture_url: &str) -> Cape {
        if texture_url.is_empty() {
            return self.empty_cape.clone();
        }

        // Check cache first
        if let Some(cached) = self.get_cached_cape(texture_url) {
            return cached;
        }

        // Download cape
        match self.download_cape(texture_url).await {
            Ok(cape) => {
                self.cache_java_cape(texture_url.to_string(), cape.clone());
                cape
            }
            Err(e) => {
                tracing::debug!("Failed to download cape from {}: {}", texture_url, e);
                self.empty_cape.clone()
            }
        }
    }

    /// Download skin from URL
    async fn download_skin(&self, url: &str) -> Result<Skin, SkinDownloadError> {
        let image_data = self.download_image(url, false).await?;
        Ok(Skin::new(url, image_data))
    }

    /// Download cape from URL
    async fn download_cape(&self, url: &str) -> Result<Cape, SkinDownloadError> {
        let image_data = self.download_image(url, true).await?;

        // Extract cape ID from URL (last segment)
        let cape_id = url
            .rsplit('/')
            .next()
            .unwrap_or("unknown")
            .to_string();

        Ok(Cape::new(url, cape_id, image_data))
    }

    /// Download image from URL and convert to RGBA bytes
    async fn download_image(&self, url: &str, is_cape: bool) -> Result<Vec<u8>, SkinDownloadError> {
        // Use reqwest for HTTP download
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|e| SkinDownloadError::HttpError(e.to_string()))?;

        let response = client
            .get(url)
            .header("User-Agent", "Geyserite/1.0")
            .send()
            .await
            .map_err(|e| SkinDownloadError::HttpError(e.to_string()))?;

        if !response.status().is_success() {
            return Err(SkinDownloadError::HttpError(format!(
                "HTTP {}", response.status()
            )));
        }

        let bytes = response
            .bytes()
            .await
            .map_err(|e| SkinDownloadError::HttpError(e.to_string()))?;

        // Decode PNG to RGBA
        let image = image::load_from_memory(&bytes)
            .map_err(|e| SkinDownloadError::ImageError(e.to_string()))?;

        let rgba = image.to_rgba8();
        let (width, height) = rgba.dimensions();

        // Validate/resize image
        let final_image = if is_cape {
            self.process_cape_image(rgba, width, height)?
        } else {
            self.process_skin_image(rgba, width, height)?
        };

        Ok(final_image)
    }

    /// Process skin image (resize if needed)
    fn process_skin_image(
        &self,
        image: image::RgbaImage,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, SkinDownloadError> {
        // Bedrock max width is 128
        if width > 128 {
            let scale_factor = width / 128;
            let new_height = if height >= 256 {
                height / scale_factor
            } else {
                128
            };

            let resized = image::imageops::resize(
                &image,
                128,
                new_height,
                image::imageops::FilterType::Triangle,
            );
            Ok(resized.into_raw())
        } else {
            Ok(image.into_raw())
        }
    }

    /// Process cape image (resize to 64x32 if needed)
    fn process_cape_image(
        &self,
        image: image::RgbaImage,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, SkinDownloadError> {
        if width > 64 || height > 32 {
            // Scale down to 64x32
            let resized = image::imageops::resize(
                &image,
                64,
                32,
                image::imageops::FilterType::Triangle,
            );
            Ok(resized.into_raw())
        } else if width < 64 || height < 32 {
            // Bedrock doesn't like smaller capes, pad to 64x32
            let mut padded = image::RgbaImage::new(64, 32);
            image::imageops::overlay(&mut padded, &image, 0, 0);
            Ok(padded.into_raw())
        } else {
            Ok(image.into_raw())
        }
    }

    /// Clear expired entries from all caches
    pub fn cleanup_expired(&self) {
        self.java_skins.write().retain(|_, e| !e.is_expired());
        self.java_capes.write().retain(|_, e| !e.is_expired());
        self.bedrock_skins.write().retain(|_, e| !e.is_expired());
        self.bedrock_capes.write().retain(|_, e| !e.is_expired());
    }
}

impl Default for SkinProvider {
    fn default() -> Self {
        Self::new()
    }
}

/// Bedrock skin info needed for fallback lookups
#[derive(Debug, Clone)]
pub struct BedrockSkinInfo {
    /// Skin ID
    pub skin_id: String,
    /// Cape ID
    pub cape_id: String,
}

/// Skin download errors
#[derive(Debug, thiserror::Error)]
pub enum SkinDownloadError {
    #[error("HTTP error: {0}")]
    HttpError(String),
    #[error("Image error: {0}")]
    ImageError(String),
}

/// Global skin provider instance
static SKIN_PROVIDER: once_cell::sync::OnceCell<Arc<SkinProvider>> = once_cell::sync::OnceCell::new();

/// Get or initialize the global skin provider
pub fn skin_provider() -> &'static Arc<SkinProvider> {
    SKIN_PROVIDER.get_or_init(|| Arc::new(SkinProvider::new()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_skin_creation() {
        let skin = create_empty_skin();
        assert_eq!(skin.texture_url(), "geysermc:empty");
        assert!(skin.failed());
        // 64x64 RGBA = 16384 bytes
        assert_eq!(skin.skin_data().len(), 64 * 64 * 4);
    }

    #[test]
    fn test_empty_cape_creation() {
        let cape = create_empty_cape();
        assert_eq!(cape.cape_id(), "no-cape");
        assert!(cape.failed());
        assert!(cape.cape_data().is_empty());
    }

    #[test]
    fn test_cache_operations() {
        let provider = SkinProvider::new();

        // Test skin caching
        let skin = Skin::new("test-url", vec![1, 2, 3, 4]);
        provider.cache_java_skin("test-url".to_string(), skin.clone());

        let cached = provider.get_cached_skin("test-url");
        assert!(cached.is_some());
        assert_eq!(cached.unwrap().skin_data(), &[1, 2, 3, 4]);

        // Test cape caching
        let cape = Cape::new("cape-url", "cape-id", vec![5, 6, 7, 8]);
        provider.cache_java_cape("cape-url".to_string(), cape);

        let cached = provider.get_cached_cape("cape-url");
        assert!(cached.is_some());
        assert_eq!(cached.unwrap().cape_data(), &[5, 6, 7, 8]);
    }

    #[test]
    fn test_bedrock_skin_storage() {
        let provider = SkinProvider::new();

        provider.store_bedrock_skin("bedrock-skin-id".to_string(), vec![10, 20, 30]);
        let skin = provider.get_bedrock_skin("bedrock-skin-id");
        assert!(skin.is_some());
        assert_eq!(skin.unwrap().skin_data(), &[10, 20, 30]);
    }
}
