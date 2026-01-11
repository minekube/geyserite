//! Cape data for player capes
//!
//! Ported from: org/geysermc/geyser/api/skin/Cape.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/skin/Cape.java

/// Represents a player cape
///
/// Ported from: org/geysermc/geyser/api/skin/Cape.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/skin/Cape.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cape {
    /// The URL of the cape texture
    pub texture_url: String,
    /// The ID of the cape
    pub cape_id: String,
    /// The raw cape image data in ARGB format
    pub cape_data: Vec<u8>,
    /// If the cape failed to load (for fallback capes)
    pub failed: bool,
}

impl Cape {
    /// Create a new cape with all parameters
    ///
    /// # Parameters
    /// - `texture_url`: The URL of the cape texture
    /// - `cape_id`: The ID of the cape
    /// - `cape_data`: The raw cape image data in ARGB format
    /// - `failed`: If the cape failed to load
    pub fn new(texture_url: String, cape_id: String, cape_data: Vec<u8>, failed: bool) -> Self {
        Self {
            texture_url,
            cape_id,
            cape_data,
            failed,
        }
    }

    /// Create a new cape that loaded successfully
    ///
    /// # Parameters
    /// - `texture_url`: The URL of the cape texture
    /// - `cape_id`: The ID of the cape
    /// - `cape_data`: The raw cape image data in ARGB format
    pub fn from_data(texture_url: String, cape_id: String, cape_data: Vec<u8>) -> Self {
        Self::new(texture_url, cape_id, cape_data, false)
    }
}
