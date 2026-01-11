//! Skin data for player skins
//!
//! Ported from: org/geysermc/geyser/api/skin/Skin.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/skin/Skin.java

/// Represents a player skin
///
/// Ported from: org/geysermc/geyser/api/skin/Skin.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/skin/Skin.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skin {
    /// The URL/ID of the skin texture
    pub texture_url: String,
    /// The raw skin image data in ARGB format
    pub skin_data: Vec<u8>,
    /// If the skin failed to load (for fallback skins)
    pub failed: bool,
}

impl Skin {
    /// Create a new skin with all parameters
    ///
    /// # Parameters
    /// - `texture_url`: The URL/ID of the skin texture
    /// - `skin_data`: The raw skin image data in ARGB format
    /// - `failed`: If the skin failed to load
    pub fn new(texture_url: String, skin_data: Vec<u8>, failed: bool) -> Self {
        Self {
            texture_url,
            skin_data,
            failed,
        }
    }

    /// Create a new skin that loaded successfully
    ///
    /// # Parameters
    /// - `texture_url`: The URL/ID of the skin texture
    /// - `skin_data`: The raw skin image data in ARGB format
    pub fn from_data(texture_url: String, skin_data: Vec<u8>) -> Self {
        Self::new(texture_url, skin_data, false)
    }
}
