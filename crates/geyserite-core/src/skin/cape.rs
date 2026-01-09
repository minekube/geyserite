//! Cape data types
//!
//! Ported from: org/geysermc/geyser/api/skin/Cape.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/skin/Cape.java

/// Represents a player cape (API record type)
///
/// Ported from: org/geysermc/geyser/api/skin/Cape.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/skin/Cape.java
#[derive(Debug, Clone)]
pub struct ApiCape {
    /// The URL of the cape texture
    pub texture_url: String,
    /// The ID of the cape
    pub cape_id: String,
    /// The raw cape image data in ARGB format
    pub cape_data: Vec<u8>,
    /// Whether the cape failed to load (for fallback capes)
    pub failed: bool,
}

impl ApiCape {
    /// Create a new cape
    pub fn new(texture_url: impl Into<String>, cape_id: impl Into<String>, cape_data: Vec<u8>) -> Self {
        Self {
            texture_url: texture_url.into(),
            cape_id: cape_id.into(),
            cape_data,
            failed: false,
        }
    }

    /// Create a new cape with failed status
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

    /// Create an empty/failed cape
    pub fn empty() -> Self {
        Self {
            texture_url: String::new(),
            cape_id: String::new(),
            cape_data: Vec::new(),
            failed: true,
        }
    }

    /// Check if cape has data
    pub fn has_data(&self) -> bool {
        !self.cape_data.is_empty()
    }

    /// Get cape dimensions (standard is 64x32)
    pub fn dimensions(&self) -> (u32, u32) {
        // Cape textures are typically 64x32 pixels, 4 bytes per pixel (ARGB)
        let expected_size = 64 * 32 * 4;
        if self.cape_data.len() == expected_size {
            (64, 32)
        } else {
            // Could be a higher resolution cape (128x64, etc.)
            let high_res_size = 128 * 64 * 4;
            if self.cape_data.len() == high_res_size {
                (128, 64)
            } else {
                (0, 0) // Unknown format
            }
        }
    }
}

impl Default for ApiCape {
    fn default() -> Self {
        Self::empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_api_cape_creation() {
        let cape = ApiCape::new(
            "https://example.com/cape.png",
            "test_cape",
            vec![0u8; 64 * 32 * 4],
        );

        assert_eq!(cape.texture_url, "https://example.com/cape.png");
        assert_eq!(cape.cape_id, "test_cape");
        assert!(!cape.failed);
        assert!(cape.has_data());
    }

    #[test]
    fn test_api_cape_dimensions() {
        let cape = ApiCape::new("url", "id", vec![0u8; 64 * 32 * 4]);
        assert_eq!(cape.dimensions(), (64, 32));

        let high_res = ApiCape::new("url", "id", vec![0u8; 128 * 64 * 4]);
        assert_eq!(high_res.dimensions(), (128, 64));

        let unknown = ApiCape::new("url", "id", vec![0u8; 100]);
        assert_eq!(unknown.dimensions(), (0, 0));
    }

    #[test]
    fn test_empty_cape() {
        let cape = ApiCape::empty();
        assert!(cape.failed);
        assert!(!cape.has_data());
    }
}
