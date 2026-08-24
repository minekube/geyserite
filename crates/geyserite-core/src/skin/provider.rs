//! Skin provider and caching
//!
//! Ported from: org/geysermc/geyser/skin/SkinProvider.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/skin/SkinProvider.java
//!
//! Handles downloading, caching, and processing of player skins and capes.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use parking_lot::RwLock;
use uuid::Uuid;

use base64::Engine;

use super::provided::ProvidedSkins;
use super::types::{Cape, GameProfileData, Skin, SkinAndCape, SkinData, SkinGeometry};

/// Time to cache skins/capes before expiring (1 hour)
const CACHE_DURATION: Duration = Duration::from_secs(3600);

/// Pixels in the Java skin base layer that must be opaque. Mojang's skin server accepts
/// transparency in these areas, but Bedrock treats it differently; Java Geyser applies these
/// exact masks before forwarding the skin.
static SKIN_MASK: LazyLock<Vec<u8>> = LazyLock::new(|| {
    base64::engine::general_purpose::STANDARD
        .decode("AP//AAAAAAAA//8AAAAAAAD//wAAAAAAAP//AAAAAAAA//8AAAAAAAD//wAAAAAAAP//AAAAAAAA//8AAAAAAP////8AAAAA/////wAAAAD/////AAAAAP////8AAAAA/////wAAAAD/////AAAAAP////8AAAAA/////wAAAADwD/D/D/8AAPAP8P8P/wAA8A/w/w//AADwD/D/D/8AAP///////w8A////////DwD///////8PAP///////w8A////////DwD///////8PAP///////w8A////////DwD///////8PAP///////w8A////////DwD///////8PAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAADwD/APAAAAAPAP8A8AAAAA8A/wDwAAAADwD/APAAAAAP////8AAAAA/////wAAAAD/////AAAAAP////8AAAAA/////wAAAAD/////AAAAAP////8AAAAA/////wAAAAD/////AAAAAP////8AAAAA/////wAAAAD/////AAA=")
        .expect("SkinProvider SKIN_MASK is valid base64")
});

static SKIN_MASK_LEGACY: LazyLock<Vec<u8>> = LazyLock::new(|| {
    base64::engine::general_purpose::STANDARD
        .decode("AP//AAAAAAAA//8AAAAAAAD//wAAAAAAAP//AAAAAAAA//8AAAAAAAD//wAAAAAAAP//AAAAAAAA//8AAAAAAP////8AAAAA/////wAAAAD/////AAAAAP////8AAAAA/////wAAAAD/////AAAAAP////8AAAAA/////wAAAADwD/D/D/APAPAP8P8P8A8A8A/w/w/wDwDwD/D/D/APAP////////8A/////////wD/////////AP////////8A/////////wD/////////AP////////8A/////////wD/////////AP////////8A/////////wD/////////AA==")
        .expect("SkinProvider SKIN_MASK_LEGACY is valid base64")
});

/// Empty skin (pink/black checkerboard pattern)
///
/// Ported from: `SkinProvider`'s static initializer building `EMPTY_SKIN`
/// (SkinProvider.java:106-125). The boundary is `y > 32`, not `y >= 32` -
/// at exactly `y == 32` Java falls into the "else" (`y <= 32`) branch.
fn create_empty_skin() -> Skin {
    // Generate 64x64 pink/black checkerboard pattern (emergency fallback)
    const PINK: u32 = 0xFFF800F8;
    const BLACK: u32 = 0xFF000000;

    let mut data = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64 {
        for x in 0..64 {
            let color = if y > 32 {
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

/// Escapes a string the way json-simple's `JSONValue.escape()` does (only
/// the handful of JSON-significant characters need escaping for our one
/// caller below, but this mirrors the general algorithm rather than special
/// -casing just quotes).
fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Build the fixed pink/black-checkerboard "no skin" serialized skin sent for
/// non-player waypoint entities (Bedrock rejects a `PlayerListPacket` entry
/// with no skin at all).
///
/// Ported from: `SkinProvider.EMPTY_SERIALIZED_SKIN` (SkinProvider.java:137-146):
/// ```java
/// EMPTY_SERIALIZED_SKIN = SerializedSkin.builder()
///     .fullSkinId("emptyFullSkinId")
///     .skinId("skinId")
///     .skinData(ImageData.of(EMPTY_SKIN.skinData()))
///     .capeData(ImageData.EMPTY)
///     .geometryName(SkinGeometry.SLIM.geometryName())
///     .geometryData(SkinGeometry.SLIM.geometryData())
///     .premium(true)
///     .build();
/// ```
/// `SerializedSkin.getSkinResourcePatch()` lazily derives the wire
/// `skinResourcePatch` from the legacy `geometryName` field when
/// `skinResourcePatch` itself was never set (as here):
/// `{"geometry" : {"default" : "<escaped geometryName>"}}` - since
/// `SkinGeometry.SLIM.geometryName()` is itself already a JSON string
/// (`{"geometry" :{"default" :"geometry.humanoid.customSlim"}}`), this
/// produces a JSON string containing an escaped JSON string. That's odd, but
/// it's what Java puts on the wire, and this entity is never actually
/// rendered as a visible player model (it exists only so Bedrock accepts the
/// synthetic waypoint entry), so we replicate it exactly rather than "fixing"
/// it. `SerializedSkin.getSkinColor()` similarly lazily derives from the
/// (unset, so default-transparent) `color` field to `"#0"`.
pub fn empty_serialized_skin() -> bedrock_protocol_rs::packet::PlayerListSkin {
    use bedrock_protocol_rs::packet::PlayerListSkin;

    const LEGACY_GEOMETRY_NAME: &str =
        "{\"geometry\" :{\"default\" :\"geometry.humanoid.customSlim\"}}";

    let skin_resource_patch = format!(
        "{{\"geometry\" : {{\"default\" : \"{}\"}}}}",
        json_escape(LEGACY_GEOMETRY_NAME)
    );

    let empty_skin = create_empty_skin();

    PlayerListSkin {
        skin_id: "skinId".to_string(),
        play_fab_id: String::new(),
        skin_resource_patch,
        skin_width: 64,
        skin_height: 64,
        skin_data: empty_skin.skin_data().to_vec(),
        animations: Vec::new(),
        cape_width: 0,
        cape_height: 0,
        cape_data: Vec::new(),
        geometry_data: String::new(),
        geometry_data_engine_version: "0.0.0".to_string(),
        animation_data: String::new(),
        cape_id: String::new(),
        full_skin_id: "emptyFullSkinId".to_string(),
        arm_size: "wide".to_string(),
        skin_color: "#0".to_string(),
        persona_pieces: Vec::new(),
        tint_colors: Vec::new(),
        premium: true,
        persona: false,
        cape_on_classic: false,
        primary_user: false,
        override_arm_size: false,
        trusted: false,
        profile_hash: String::new(),
    }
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
    async fn request_skin(&self, _: Uuid, texture_url: &str) -> Skin {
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
        // Ported from: `SkinProvider.downloadImage`'s `TextureUrlChecker.isAllowedTextureDomain`
        // guard. The texture URL is fully controlled by whichever Java server this session is
        // connected to (via the player's `textures` game profile property) - without this
        // check, a malicious or compromised server could point it at an internal/private
        // address and this server would fetch it (SSRF). Java returns a blank placeholder image
        // on rejection instead of erroring; this port's callers already fall back to
        // `empty_skin`/`empty_cape` on any `Err`, which is the same observable outcome.
        if !super::texture_url_checker::is_allowed_texture_domain(url) {
            return Err(SkinDownloadError::DisallowedDomain(url.to_string()));
        }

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
            self.process_skin_image(rgba, width, height, url)?
        };

        Ok(final_image)
    }

    /// Validate a Java skin and force the base layer opaque using Geyser's exact pixel mask.
    fn process_skin_image(
        &self,
        mut image: image::RgbaImage,
        width: u32,
        height: u32,
        url: &str,
    ) -> Result<Vec<u8>, SkinDownloadError> {
        let mask = match (width, height) {
            (64, 32) => &*SKIN_MASK_LEGACY,
            (64, 64) => &*SKIN_MASK,
            _ => {
                return Err(SkinDownloadError::ImageError(format!(
                    "Discarding incorrectly sized ({width}x{height}) skin texture from {url}"
                )));
            }
        };

        for (index, pixel) in image.pixels_mut().enumerate() {
            if ((mask[index >> 3] >> (index & 7)) & 1) != 0 {
                pixel.0[3] = u8::MAX;
            }
        }

        Ok(image.into_raw())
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
    #[error("texture URL domain not allowed: {0}")]
    DisallowedDomain(String),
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
    fn java_skin_base_layer_mask_is_applied_exactly() {
        let provider = SkinProvider::new();

        for height in [32, 64] {
            let image = image::RgbaImage::from_pixel(64, height, image::Rgba([1, 2, 3, 7]));
            let data = provider
                .process_skin_image(image, 64, height, "https://example.test/skin.png")
                .expect("valid Java skin dimensions");

            // Both Java masks begin with an unset byte followed by a set byte. This verifies
            // the exact least-significant-bit-first mask traversal used by SkinProvider.java.
            assert_eq!(data[3], 7);
            assert_eq!(data[(8 * 4) + 3], 255);
        }
    }

    #[test]
    fn incorrectly_sized_java_skin_is_rejected() {
        let provider = SkinProvider::new();
        let image = image::RgbaImage::new(128, 128);
        let error = provider
            .process_skin_image(image, 128, 128, "https://example.test/skin.png")
            .expect_err("Java Geyser rejects non-64-wide skins");

        assert_eq!(
            error.to_string(),
            "Image error: Discarding incorrectly sized (128x128) skin texture from https://example.test/skin.png"
        );
    }

    /// Ported from: SkinProvider.java:110-124's checkerboard loop - verifies the
    /// `y > 32` boundary (not `y >= 32`) is honored, matching Java exactly.
    #[test]
    fn test_empty_skin_checkerboard_boundary() {
        let skin = create_empty_skin();
        let data = skin.skin_data();
        const BLACK: [u8; 4] = [0, 0, 0, 255];
        const PINK: [u8; 4] = [248, 0, 248, 255];
        let pixel = |x: usize, y: usize| -> [u8; 4] {
            let idx = (y * 64 + x) * 4;
            [data[idx], data[idx + 1], data[idx + 2], data[idx + 3]]
        };
        // Row 32 (y == 32, not `y > 32`) must use the y<=32 branch: x<32 -> pink, x>=32 -> black.
        assert_eq!(pixel(0, 32), PINK);
        assert_eq!(pixel(32, 32), BLACK);
        // Row 33 (y > 32) flips: x<32 -> black, x>=32 -> pink.
        assert_eq!(pixel(0, 33), BLACK);
        assert_eq!(pixel(32, 33), PINK);
    }

    /// Ported from: SkinProvider.java:137-146 (`EMPTY_SERIALIZED_SKIN`). Cross-checks
    /// the derived `skinResourcePatch` against the value Java's
    /// `SerializedSkin.getSkinResourcePatch()` -> `convertLegacyGeometryName()` ->
    /// `JSONValue.escape()` produces for `SkinGeometry.SLIM.geometryName()`.
    #[test]
    fn test_empty_serialized_skin() {
        let skin = empty_serialized_skin();
        assert_eq!(skin.skin_id, "skinId");
        assert_eq!(skin.full_skin_id, "emptyFullSkinId");
        assert_eq!(skin.skin_width, 64);
        assert_eq!(skin.skin_height, 64);
        assert_eq!(skin.skin_data.len(), 64 * 64 * 4);
        assert!(skin.cape_data.is_empty());
        assert!(skin.premium);
        assert_eq!(skin.geometry_data_engine_version, "0.0.0");
        assert_eq!(skin.skin_color, "#0");
        assert_eq!(
            skin.skin_resource_patch,
            "{\"geometry\" : {\"default\" : \"{\\\"geometry\\\" :{\\\"default\\\" :\\\"geometry.humanoid.customSlim\\\"}}\"}}"
        );
    }

    #[test]
    fn test_json_escape() {
        assert_eq!(json_escape("plain"), "plain");
        assert_eq!(json_escape("has \"quotes\""), "has \\\"quotes\\\"");
        assert_eq!(json_escape("back\\slash"), "back\\\\slash");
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
