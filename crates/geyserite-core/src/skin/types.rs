//! Skin data types
//!
//! Ported from: org/geysermc/geyser/api/skin/*.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/skin

/// Represents a player skin
///
/// Ported from: org/geysermc/geyser/api/skin/Skin.java
#[derive(Debug, Clone)]
pub struct Skin {
    /// The URL/ID of the skin texture
    pub texture_url: String,
    /// The raw skin image data in RGBA format
    pub skin_data: Vec<u8>,
    /// Whether the skin failed to load (fallback skin)
    pub failed: bool,
}

impl Skin {
    /// Create a new skin
    pub fn new(texture_url: impl Into<String>, skin_data: Vec<u8>) -> Self {
        Self {
            texture_url: texture_url.into(),
            skin_data,
            failed: false,
        }
    }

    /// Create a new skin with failure state
    pub fn with_failed(texture_url: impl Into<String>, skin_data: Vec<u8>, failed: bool) -> Self {
        Self {
            texture_url: texture_url.into(),
            skin_data,
            failed,
        }
    }

    /// Get the texture URL
    pub fn texture_url(&self) -> &str {
        &self.texture_url
    }

    /// Get the raw skin data
    pub fn skin_data(&self) -> &[u8] {
        &self.skin_data
    }

    /// Check if this is a failed/fallback skin
    pub fn failed(&self) -> bool {
        self.failed
    }
}

/// Represents a player cape
///
/// Ported from: org/geysermc/geyser/api/skin/Cape.java
#[derive(Debug, Clone)]
pub struct Cape {
    /// The URL of the cape texture
    pub texture_url: String,
    /// The ID of the cape
    pub cape_id: String,
    /// The raw cape image data in RGBA format
    pub cape_data: Vec<u8>,
    /// Whether the cape failed to load
    pub failed: bool,
}

impl Cape {
    /// Create a new cape
    pub fn new(texture_url: impl Into<String>, cape_id: impl Into<String>, cape_data: Vec<u8>) -> Self {
        Self {
            texture_url: texture_url.into(),
            cape_id: cape_id.into(),
            cape_data,
            failed: false,
        }
    }

    /// Create a new cape with failure state
    pub fn with_failed(
        texture_url: impl Into<String>,
        cape_id: impl Into<String>,
        cape_data: Vec<u8>,
        failed: bool,
    ) -> Self {
        Self {
            texture_url: texture_url.into(),
            cape_id: cape_id.into(),
            cape_data,
            failed,
        }
    }

    /// Get the texture URL
    pub fn texture_url(&self) -> &str {
        &self.texture_url
    }

    /// Get the cape ID
    pub fn cape_id(&self) -> &str {
        &self.cape_id
    }

    /// Get the raw cape data
    pub fn cape_data(&self) -> &[u8] {
        &self.cape_data
    }

    /// Check if this is a failed/empty cape
    pub fn failed(&self) -> bool {
        self.failed
    }

    /// Create an empty cape (no cape)
    pub fn empty() -> Self {
        Self {
            texture_url: String::new(),
            cape_id: String::new(),
            cape_data: Vec::new(),
            failed: true, // Mark as failed since there's no cape
        }
    }
}

/// Represents skin geometry
///
/// Ported from: org/geysermc/geyser/api/skin/SkinGeometry.java
#[derive(Debug, Clone)]
pub struct SkinGeometry {
    /// The name of the geometry (JSON format)
    pub geometry_name: String,
    /// The geometry data (JSON format)
    pub geometry_data: String,
}

impl SkinGeometry {
    /// Create a new skin geometry
    pub fn new(geometry_name: impl Into<String>, geometry_data: impl Into<String>) -> Self {
        Self {
            geometry_name: geometry_name.into(),
            geometry_data: geometry_data.into(),
        }
    }

    /// Get the geometry name JSON
    pub fn geometry_name(&self) -> &str {
        &self.geometry_name
    }

    /// Get the geometry data JSON
    pub fn geometry_data(&self) -> &str {
        &self.geometry_data
    }

    /// Wide (Steve) geometry
    pub fn wide() -> Self {
        Self::get_legacy(false)
    }

    /// Slim (Alex) geometry
    pub fn slim() -> Self {
        Self::get_legacy(true)
    }

    /// Generate legacy geometry (wide or slim)
    fn get_legacy(is_slim: bool) -> Self {
        let suffix = if is_slim { "Slim" } else { "" };
        Self {
            geometry_name: format!(
                "{{\"geometry\" :{{\"default\" :\"geometry.humanoid.custom{}\"}}}}",
                suffix
            ),
            geometry_data: String::new(),
        }
    }

    /// Default geometry (wide/Steve model)
    pub fn default_geometry() -> Self {
        Self::wide()
    }

    /// Geometry for wearing a custom skull (wide model)
    ///
    /// Uses geometry.humanoid.wearingCustomSkull which has the head
    /// rendered as a separate attachment point.
    pub fn wearing_custom_skull() -> Self {
        Self {
            geometry_name: "{\"geometry\" :{\"default\" :\"geometry.humanoid.wearingCustomSkull\"}}".to_string(),
            // The geometry data would normally be loaded from resources
            // For now, we use empty data which means the client uses default
            geometry_data: String::new(),
        }
    }

    /// Geometry for wearing a custom skull (slim model)
    ///
    /// Uses geometry.humanoid.wearingCustomSkullSlim for players with slim arms.
    pub fn wearing_custom_skull_slim() -> Self {
        Self {
            geometry_name: "{\"geometry\" :{\"default\" :\"geometry.humanoid.wearingCustomSkullSlim\"}}".to_string(),
            geometry_data: String::new(),
        }
    }
}

impl Default for SkinGeometry {
    fn default() -> Self {
        Self::wide()
    }
}

/// Combined skin data (skin + cape + geometry)
///
/// Ported from: org/geysermc/geyser/api/skin/SkinData.java
#[derive(Debug, Clone)]
pub struct SkinData {
    /// The skin
    pub skin: Skin,
    /// The cape
    pub cape: Cape,
    /// The geometry
    pub geometry: SkinGeometry,
}

impl SkinData {
    /// Create new skin data
    pub fn new(skin: Skin, cape: Cape, geometry: SkinGeometry) -> Self {
        Self { skin, cape, geometry }
    }

    /// Get the skin
    pub fn skin(&self) -> &Skin {
        &self.skin
    }

    /// Get the cape
    pub fn cape(&self) -> &Cape {
        &self.cape
    }

    /// Get the geometry
    pub fn geometry(&self) -> &SkinGeometry {
        &self.geometry
    }
}

/// Skin and cape pair (intermediate result)
#[derive(Debug, Clone)]
pub struct SkinAndCape {
    /// The skin
    pub skin: Skin,
    /// The cape
    pub cape: Cape,
}

impl SkinAndCape {
    /// Create a new skin and cape pair
    pub fn new(skin: Skin, cape: Cape) -> Self {
        Self { skin, cape }
    }
}

/// Game profile texture data parsed from Java
#[derive(Debug, Clone)]
pub struct GameProfileData {
    /// Skin texture URL
    pub skin_url: String,
    /// Cape texture URL (optional)
    pub cape_url: Option<String>,
    /// Whether this is an Alex (slim) model
    pub is_alex: bool,
}

impl GameProfileData {
    /// Create new game profile data
    pub fn new(skin_url: impl Into<String>, cape_url: Option<String>, is_alex: bool) -> Self {
        Self {
            skin_url: skin_url.into(),
            cape_url,
            is_alex,
        }
    }

    /// Parse game profile data from base64-encoded JSON textures property
    pub fn from_textures_property(encoded_json: &str) -> Option<Self> {
        use base64::{engine::general_purpose::STANDARD, Engine};

        // Decode base64
        let json_bytes = STANDARD.decode(encoded_json).ok()?;
        let json_str = String::from_utf8(json_bytes).ok()?;

        // Parse JSON
        let value: serde_json::Value = serde_json::from_str(&json_str).ok()?;

        let textures = value.get("textures")?;
        let skin_texture = textures.get("SKIN")?;

        // Get skin URL (required)
        let skin_url = skin_texture.get("url")?.as_str()?;

        // Skip Floodgate default Steve
        const DEFAULT_FLOODGATE_STEVE: &str = "https://textures.minecraft.net/texture/31f477eb1a7beee631c2ca64d06f8f68fa93a3386d04452ab27f43acdf1b60cb";
        if skin_url == DEFAULT_FLOODGATE_STEVE {
            return None;
        }

        // Ensure HTTPS
        let skin_url = skin_url.replace("http://", "https://");

        // Check if Alex model (has metadata)
        let is_alex = skin_texture.get("metadata").is_some();

        // Get cape URL (optional)
        let cape_url = textures
            .get("CAPE")
            .and_then(|c| c.get("url"))
            .and_then(|u| u.as_str())
            .map(|u| u.replace("http://", "https://"));

        Some(Self {
            skin_url,
            cape_url,
            is_alex,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;

    #[test]
    fn test_skin_creation() {
        let skin = Skin::new("http://example.com/skin.png", vec![1, 2, 3, 4]);
        assert_eq!(skin.texture_url(), "http://example.com/skin.png");
        assert_eq!(skin.skin_data(), &[1, 2, 3, 4]);
        assert!(!skin.failed());
    }

    #[test]
    fn test_cape_creation() {
        let cape = Cape::new("http://example.com/cape.png", "cape-id", vec![5, 6, 7, 8]);
        assert_eq!(cape.texture_url(), "http://example.com/cape.png");
        assert_eq!(cape.cape_id(), "cape-id");
        assert!(!cape.failed());
    }

    #[test]
    fn test_geometry_legacy() {
        let wide = SkinGeometry::wide();
        assert!(wide.geometry_name().contains("geometry.humanoid.custom\""));
        assert!(!wide.geometry_name().contains("Slim"));

        let slim = SkinGeometry::slim();
        assert!(slim.geometry_name().contains("geometry.humanoid.customSlim"));
    }

    #[test]
    fn test_game_profile_data_parse() {
        // Base64-encoded test JSON
        let json = r#"{"textures":{"SKIN":{"url":"https://textures.minecraft.net/texture/abc123"}}}"#;
        let encoded = base64::engine::general_purpose::STANDARD.encode(json);

        let data = GameProfileData::from_textures_property(&encoded).unwrap();
        assert_eq!(data.skin_url, "https://textures.minecraft.net/texture/abc123");
        assert!(data.cape_url.is_none());
        assert!(!data.is_alex);
    }

    #[test]
    fn test_game_profile_data_with_alex() {
        let json = r#"{"textures":{"SKIN":{"url":"https://textures.minecraft.net/texture/abc123","metadata":{"model":"slim"}}}}"#;
        let encoded = base64::engine::general_purpose::STANDARD.encode(json);

        let data = GameProfileData::from_textures_property(&encoded).unwrap();
        assert!(data.is_alex);
    }

    #[test]
    fn test_game_profile_data_with_cape() {
        let json = r#"{"textures":{"SKIN":{"url":"https://textures.minecraft.net/texture/abc"},"CAPE":{"url":"https://textures.minecraft.net/texture/cape123"}}}"#;
        let encoded = base64::engine::general_purpose::STANDARD.encode(json);

        let data = GameProfileData::from_textures_property(&encoded).unwrap();
        assert_eq!(data.cape_url.as_deref(), Some("https://textures.minecraft.net/texture/cape123"));
    }
}
