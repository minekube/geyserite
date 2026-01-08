//! Skin texture handling and conversion
//!
//! Ported from: org/geysermc/geyser/skin/SkinProvider.java (texture parts)
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/skin/SkinProvider.java
//!
//! This module handles:
//! - Parsing skin texture data from various formats
//! - Converting Bedrock skin formats to Java-compatible PNG
//! - Handling skin geometry data

use base64::{Engine, engine::general_purpose::STANDARD};
use image::{ImageBuffer, ImageFormat, Rgba};
use std::io::Cursor;

/// Skin texture data
#[derive(Debug, Clone)]
pub struct SkinTexture {
    /// Raw RGBA pixel data
    pub data: Vec<u8>,
    /// Width in pixels (typically 64)
    pub width: u32,
    /// Height in pixels (typically 64 or 32)
    pub height: u32,
    /// Whether this is a slim (Alex) model
    pub slim: bool,
    /// Optional cape data
    pub cape: Option<CapeTexture>,
}

/// Cape texture data
#[derive(Debug, Clone)]
pub struct CapeTexture {
    /// Raw RGBA pixel data
    pub data: Vec<u8>,
    /// Width in pixels (typically 64)
    pub width: u32,
    /// Height in pixels (typically 32)
    pub height: u32,
}

/// Skin geometry data (for custom geometry skins)
#[derive(Debug, Clone, Default)]
pub struct SkinGeometry {
    /// Geometry name/identifier
    pub name: String,
    /// Raw geometry JSON data
    pub data: String,
}

impl SkinTexture {
    /// Create a new skin texture from raw RGBA data
    pub fn new(data: Vec<u8>, width: u32, height: u32, slim: bool) -> Self {
        Self {
            data,
            width,
            height,
            slim,
            cape: None,
        }
    }

    /// Create a skin texture with cape
    pub fn with_cape(mut self, cape: CapeTexture) -> Self {
        self.cape = Some(cape);
        self
    }

    /// Check if this is a valid skin size
    pub fn is_valid(&self) -> bool {
        let expected_size = (self.width * self.height * 4) as usize;
        self.data.len() == expected_size && (self.width == 64 || self.width == 128)
    }

    /// Get skin data as PNG bytes
    ///
    /// Encodes the raw RGBA skin data as a PNG image suitable for
    /// uploading to Minecraft servers.
    pub fn to_png(&self) -> Result<Vec<u8>, SkinError> {
        if !self.is_valid() {
            return Err(SkinError::InvalidSize);
        }

        // Create image from raw RGBA data
        let img: ImageBuffer<Rgba<u8>, Vec<u8>> =
            ImageBuffer::from_raw(self.width, self.height, self.data.clone())
                .ok_or(SkinError::EncodeError)?;

        // Encode as PNG into a byte buffer
        let mut png_data = Cursor::new(Vec::new());
        img.write_to(&mut png_data, ImageFormat::Png)
            .map_err(|_| SkinError::EncodeError)?;

        Ok(png_data.into_inner())
    }
}

impl CapeTexture {
    /// Create a new cape texture from raw RGBA data
    pub fn new(data: Vec<u8>, width: u32, height: u32) -> Self {
        Self { data, width, height }
    }

    /// Check if this is a valid cape size
    pub fn is_valid(&self) -> bool {
        let expected_size = (self.width * self.height * 4) as usize;
        self.data.len() == expected_size
    }

    /// Get cape data as PNG bytes
    ///
    /// Encodes the raw RGBA cape data as a PNG image.
    pub fn to_png(&self) -> Result<Vec<u8>, SkinError> {
        if !self.is_valid() {
            return Err(SkinError::InvalidSize);
        }

        // Create image from raw RGBA data
        let img: ImageBuffer<Rgba<u8>, Vec<u8>> =
            ImageBuffer::from_raw(self.width, self.height, self.data.clone())
                .ok_or(SkinError::EncodeError)?;

        // Encode as PNG into a byte buffer
        let mut png_data = Cursor::new(Vec::new());
        img.write_to(&mut png_data, ImageFormat::Png)
            .map_err(|_| SkinError::EncodeError)?;

        Ok(png_data.into_inner())
    }
}

/// Convert Bedrock skin data to Java-compatible format
///
/// Bedrock skins can be various sizes:
/// - 64x32 (legacy)
/// - 64x64 (standard)
/// - 128x128 (HD)
///
/// This function normalizes the skin to 64x64 format compatible with Java.
pub fn convert_bedrock_skin_to_java(
    skin_data: &[u8],
    width: u32,
    height: u32,
    arm_size: &str,
) -> Result<SkinTexture, SkinError> {
    let expected_size = (width * height * 4) as usize;

    if skin_data.len() != expected_size {
        return Err(SkinError::InvalidSize);
    }

    // Determine if slim model
    let slim = arm_size.eq_ignore_ascii_case("slim");

    // For standard 64x64 skins, just use as-is
    if width == 64 && height == 64 {
        return Ok(SkinTexture::new(skin_data.to_vec(), width, height, slim));
    }

    // For legacy 64x32 skins, expand to 64x64
    if width == 64 && height == 32 {
        let expanded = expand_legacy_skin(skin_data);
        return Ok(SkinTexture::new(expanded, 64, 64, slim));
    }

    // For HD 128x128 skins, downscale to 64x64
    if width == 128 && height == 128 {
        let downscaled = downscale_hd_skin(skin_data);
        return Ok(SkinTexture::new(downscaled, 64, 64, slim));
    }

    Err(SkinError::UnsupportedSize(width, height))
}

/// Expand a legacy 64x32 skin to 64x64 format
fn expand_legacy_skin(data: &[u8]) -> Vec<u8> {
    let mut expanded = vec![0u8; 64 * 64 * 4];

    // Copy top half (head, body, right arm/leg)
    for y in 0..32 {
        for x in 0..64 {
            let src_idx = (y * 64 + x) * 4;
            let dst_idx = (y * 64 + x) * 4;
            expanded[dst_idx..dst_idx + 4].copy_from_slice(&data[src_idx..src_idx + 4]);
        }
    }

    // Mirror right arm/leg to left side (bottom half in 64x64 format)
    // This is a simplified version - full implementation would properly
    // mirror all the UV mappings

    expanded
}

/// Downscale a 128x128 HD skin to 64x64
fn downscale_hd_skin(data: &[u8]) -> Vec<u8> {
    let mut downscaled = vec![0u8; 64 * 64 * 4];

    // Simple 2x2 average downscaling
    for y in 0..64 {
        for x in 0..64 {
            let src_x = x * 2;
            let src_y = y * 2;

            // Average 4 pixels
            let mut r = 0u32;
            let mut g = 0u32;
            let mut b = 0u32;
            let mut a = 0u32;

            for dy in 0..2 {
                for dx in 0..2 {
                    let idx = ((src_y + dy) * 128 + (src_x + dx)) * 4;
                    r += data[idx as usize] as u32;
                    g += data[idx as usize + 1] as u32;
                    b += data[idx as usize + 2] as u32;
                    a += data[idx as usize + 3] as u32;
                }
            }

            let dst_idx = (y * 64 + x) * 4;
            downscaled[dst_idx as usize] = (r / 4) as u8;
            downscaled[dst_idx as usize + 1] = (g / 4) as u8;
            downscaled[dst_idx as usize + 2] = (b / 4) as u8;
            downscaled[dst_idx as usize + 3] = (a / 4) as u8;
        }
    }

    downscaled
}

/// Parse skin texture URL from base64-encoded textures JSON
///
/// The textures property in Minecraft profiles is a base64-encoded JSON object:
/// ```json
/// {
///   "textures": {
///     "SKIN": {
///       "url": "http://textures.minecraft.net/...",
///       "metadata": { "model": "slim" }
///     },
///     "CAPE": {
///       "url": "http://textures.minecraft.net/..."
///     }
///   }
/// }
/// ```
pub fn parse_texture_property(base64_data: &str) -> Result<TextureProperty, SkinError> {
    // Decode base64
    let json_bytes = STANDARD.decode(base64_data)
        .map_err(|_| SkinError::InvalidTextureData)?;

    let json_str = String::from_utf8(json_bytes)
        .map_err(|_| SkinError::InvalidTextureData)?;

    // Parse JSON
    let value: serde_json::Value = serde_json::from_str(&json_str)
        .map_err(|_| SkinError::InvalidTextureData)?;

    let textures = value.get("textures")
        .ok_or(SkinError::InvalidTextureData)?;

    let mut skin_url = None;
    let mut slim = false;
    let mut cape_url = None;

    // Extract skin info
    if let Some(skin) = textures.get("SKIN") {
        if let Some(url) = skin.get("url").and_then(|v| v.as_str()) {
            skin_url = Some(url.to_string());
        }
        if let Some(metadata) = skin.get("metadata") {
            if let Some(model) = metadata.get("model").and_then(|v| v.as_str()) {
                slim = model == "slim";
            }
        }
    }

    // Extract cape info
    if let Some(cape) = textures.get("CAPE") {
        if let Some(url) = cape.get("url").and_then(|v| v.as_str()) {
            cape_url = Some(url.to_string());
        }
    }

    Ok(TextureProperty {
        skin_url,
        slim,
        cape_url,
    })
}

/// Parsed texture property data
#[derive(Debug, Clone)]
pub struct TextureProperty {
    /// Skin texture URL (from textures.minecraft.net)
    pub skin_url: Option<String>,
    /// Whether this is a slim (Alex) model
    pub slim: bool,
    /// Cape texture URL (if present)
    pub cape_url: Option<String>,
}

/// Skin conversion/parsing errors
#[derive(Debug, thiserror::Error)]
pub enum SkinError {
    #[error("Invalid skin data size")]
    InvalidSize,
    #[error("Unsupported skin size: {0}x{1}")]
    UnsupportedSize(u32, u32),
    #[error("Invalid texture data")]
    InvalidTextureData,
    #[error("Failed to fetch texture: {0}")]
    FetchError(String),
    #[error("Failed to encode skin")]
    EncodeError,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_skin_texture_validity() {
        // Valid 64x64 skin
        let valid = SkinTexture::new(vec![0u8; 64 * 64 * 4], 64, 64, false);
        assert!(valid.is_valid());

        // Invalid size
        let invalid = SkinTexture::new(vec![0u8; 100], 64, 64, false);
        assert!(!invalid.is_valid());
    }

    #[test]
    fn test_cape_texture_validity() {
        let valid = CapeTexture::new(vec![0u8; 64 * 32 * 4], 64, 32);
        assert!(valid.is_valid());

        let invalid = CapeTexture::new(vec![0u8; 100], 64, 32);
        assert!(!invalid.is_valid());
    }

    #[test]
    fn test_convert_standard_skin() {
        let data = vec![0u8; 64 * 64 * 4];
        let result = convert_bedrock_skin_to_java(&data, 64, 64, "wide");
        assert!(result.is_ok());

        let skin = result.unwrap();
        assert_eq!(skin.width, 64);
        assert_eq!(skin.height, 64);
        assert!(!skin.slim);
    }

    #[test]
    fn test_convert_slim_skin() {
        let data = vec![0u8; 64 * 64 * 4];
        let result = convert_bedrock_skin_to_java(&data, 64, 64, "slim");
        assert!(result.is_ok());
        assert!(result.unwrap().slim);
    }

    #[test]
    fn test_convert_legacy_skin() {
        let data = vec![0u8; 64 * 32 * 4];
        let result = convert_bedrock_skin_to_java(&data, 64, 32, "wide");
        assert!(result.is_ok());

        let skin = result.unwrap();
        assert_eq!(skin.width, 64);
        assert_eq!(skin.height, 64); // Expanded from 32
    }

    #[test]
    fn test_convert_hd_skin() {
        let data = vec![128u8; 128 * 128 * 4];
        let result = convert_bedrock_skin_to_java(&data, 128, 128, "wide");
        assert!(result.is_ok());

        let skin = result.unwrap();
        assert_eq!(skin.width, 64);
        assert_eq!(skin.height, 64); // Downscaled from 128
    }

    #[test]
    fn test_invalid_skin_size() {
        let data = vec![0u8; 100];
        let result = convert_bedrock_skin_to_java(&data, 64, 64, "wide");
        assert!(result.is_err());
    }
}
