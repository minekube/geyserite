//! Skull skin manager for player head rendering
//!
//! Ported from: org/geysermc/geyser/skin/SkullSkinManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/skin/SkullSkinManager.java
//!
//! This module handles:
//! - Building serialized skins for skull/player head blocks
//! - Skull geometry management
//! - Sending skin updates for skull entities

use uuid::Uuid;
use once_cell::sync::Lazy;

use bedrock_protocol_rs::packet::{
    PlayerSkinPacket,
    SerializedSkin,
    ImageData,
};

use super::texture::SkinGeometry;

// ============================================================================
// Skull Geometry Constants
// ============================================================================

/// Skull geometry name (resource patch JSON)
pub const SKULL_GEOMETRY_NAME: &str = r#"{"geometry" :{"default" :"geometry.humanoid.customskull"}}"#;

/// Player wearing custom skull geometry name (wide model)
pub const WEARING_SKULL_GEOMETRY_NAME: &str = r#"{"geometry" :{"default" :"geometry.humanoid.wearingCustomSkull"}}"#;

/// Player wearing custom skull geometry name (slim model)
pub const WEARING_SKULL_SLIM_GEOMETRY_NAME: &str = r#"{"geometry" :{"default" :"geometry.humanoid.wearingCustomSkullSlim"}}"#;

/// Skull geometry data (JSON)
pub static SKULL_GEOMETRY: Lazy<SkinGeometry> = Lazy::new(|| {
    SkinGeometry {
        name: SKULL_GEOMETRY_NAME.to_string(),
        data: include_str!("../../../../resources/bedrock/skin/geometry.humanoid.customskull.json").to_string(),
    }
});

/// Player wearing custom skull geometry (wide model)
pub static WEARING_SKULL_GEOMETRY: Lazy<SkinGeometry> = Lazy::new(|| {
    SkinGeometry {
        name: WEARING_SKULL_GEOMETRY_NAME.to_string(),
        data: include_str!("../../../../resources/bedrock/skin/geometry.humanoid.wearingCustomSkull.json").to_string(),
    }
});

/// Player wearing custom skull geometry (slim model)
pub static WEARING_SKULL_SLIM_GEOMETRY: Lazy<SkinGeometry> = Lazy::new(|| {
    SkinGeometry {
        name: WEARING_SKULL_SLIM_GEOMETRY_NAME.to_string(),
        data: include_str!("../../../../resources/bedrock/skin/geometry.humanoid.wearingCustomSkullSlim.json").to_string(),
    }
});

/// Empty cape constant (no cape for skulls)
pub const EMPTY_CAPE_ID: &str = "no-cape";

// ============================================================================
// Skull Skin Manager
// ============================================================================

/// Manager for skull skin operations
pub struct SkullSkinManager;

impl SkullSkinManager {
    /// Build a serialized skin for a skull block entity
    ///
    /// This creates a skin entry that can be used to render a custom player head.
    ///
    /// # Arguments
    /// * `skin_id` - The skin texture ID/URL
    /// * `skin_data` - The raw skin image data (RGBA format, typically 64x64)
    /// * `game_version` - The client's game version for geometry engine version
    ///
    /// # Returns
    /// A SerializedSkin configured for skull rendering
    pub fn build_skull_skin(
        skin_id: &str,
        skin_data: &[u8],
        game_version: &str,
    ) -> SerializedSkin {
        // Append "_skull" to skin ID to differentiate from player skins
        let full_skin_id = format!("{}_skull", skin_id);

        // Determine skin dimensions from data length
        let (width, height) = match skin_data.len() {
            8192 => (64, 32),    // Legacy single skin
            16384 => (64, 64),   // Standard skin
            32768 => (128, 64),  // Wide HD skin
            65536 => (128, 128), // Full HD skin
            _ => (64, 64),       // Default
        };

        SerializedSkin {
            skin_id: full_skin_id.clone(),
            play_fab_id: String::new(),
            skin_resource_patch: SKULL_GEOMETRY.name.clone(),
            skin_data: ImageData::new(width, height, skin_data.to_vec()),
            animations: Vec::new(),
            cape_data: ImageData::empty(), // No cape for skulls
            geometry_data: SKULL_GEOMETRY.data.clone(),
            geometry_data_engine_version: game_version.to_string(),
            animation_data: String::new(),
            premium: true,
            persona: false,
            cape_on_classic: false,
            primary_user: true,
            cape_id: EMPTY_CAPE_ID.to_string(),
            full_skin_id: full_skin_id,
            arm_size: "wide".to_string(),
            skin_color: "#0".to_string(),
            persona_pieces: Vec::new(),
            tint_colors: Vec::new(),
            overriding_player_appearance: true,
        }
    }

    /// Create a PlayerSkinPacket for updating a skull entity's skin
    ///
    /// # Arguments
    /// * `entity_uuid` - The UUID of the skull entity
    /// * `skin_id` - The skin texture ID/URL
    /// * `skin_data` - The raw skin image data (RGBA format)
    /// * `game_version` - The client's game version
    ///
    /// # Returns
    /// A PlayerSkinPacket ready to be sent to the client
    pub fn build_skull_skin_packet(
        entity_uuid: Uuid,
        skin_id: &str,
        skin_data: &[u8],
        game_version: &str,
    ) -> PlayerSkinPacket {
        let skin = Self::build_skull_skin(skin_id, skin_data, game_version);

        PlayerSkinPacket {
            uuid: entity_uuid,
            skin,
            new_skin_name: skin_id.to_string(),
            old_skin_name: String::new(),
            trusted_skin: true,
        }
    }

    /// Get the skull geometry for standalone skull blocks
    pub fn skull_geometry() -> &'static SkinGeometry {
        &SKULL_GEOMETRY
    }

    /// Get the geometry for a player wearing a custom skull (wide model)
    pub fn wearing_skull_geometry() -> &'static SkinGeometry {
        &WEARING_SKULL_GEOMETRY
    }

    /// Get the geometry for a player wearing a custom skull (slim model)
    pub fn wearing_skull_slim_geometry() -> &'static SkinGeometry {
        &WEARING_SKULL_SLIM_GEOMETRY
    }
}

// ============================================================================
// Skin Data Helpers
// ============================================================================

/// Fallback skin for when skull texture cannot be loaded
pub struct FallbackSkin;

impl FallbackSkin {
    /// Generate a simple fallback skin (pink/black checkered pattern)
    ///
    /// This matches Geyser's EMPTY_SKIN fallback.
    pub fn generate() -> Vec<u8> {
        const PINK: u32 = 0xFF_F8_00_F8; // Pink color (RGBA)
        const BLACK: u32 = 0xFF_00_00_00; // Black color (RGBA)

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

        data
    }
}

// ============================================================================
// Default Skull Skins
// ============================================================================

/// Pre-defined skull types with default textures
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkullType {
    /// Skeleton skull
    Skeleton = 0,
    /// Wither skeleton skull
    WitherSkeleton = 1,
    /// Zombie head
    Zombie = 2,
    /// Player head (custom texture)
    Player = 3,
    /// Creeper head
    Creeper = 4,
    /// Ender dragon head
    Dragon = 5,
    /// Piglin head
    Piglin = 6,
}

impl SkullType {
    /// Get skull type from block state ID
    pub fn from_id(id: u8) -> Option<Self> {
        match id {
            0 => Some(Self::Skeleton),
            1 => Some(Self::WitherSkeleton),
            2 => Some(Self::Zombie),
            3 => Some(Self::Player),
            4 => Some(Self::Creeper),
            5 => Some(Self::Dragon),
            6 => Some(Self::Piglin),
            _ => None,
        }
    }

    /// Check if this skull type uses custom textures
    pub fn uses_custom_texture(&self) -> bool {
        matches!(self, Self::Player)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_skull_geometry_loaded() {
        // Verify geometry is loaded correctly
        assert!(!SKULL_GEOMETRY.data.is_empty());
        assert!(SKULL_GEOMETRY.data.contains("geometry.humanoid.customskull"));
    }

    #[test]
    fn test_wearing_skull_geometry_loaded() {
        assert!(!WEARING_SKULL_GEOMETRY.data.is_empty());
        assert!(WEARING_SKULL_GEOMETRY.data.contains("geometry.humanoid.wearingCustomSkull"));

        assert!(!WEARING_SKULL_SLIM_GEOMETRY.data.is_empty());
        assert!(WEARING_SKULL_SLIM_GEOMETRY.data.contains("geometry.humanoid.wearingCustomSkullSlim"));
    }

    #[test]
    fn test_build_skull_skin() {
        let skin_data = vec![128u8; 64 * 64 * 4];
        let skin = SkullSkinManager::build_skull_skin(
            "test_texture_url",
            &skin_data,
            "1.21.0",
        );

        assert!(skin.skin_id.ends_with("_skull"));
        assert_eq!(skin.skin_data.width, 64);
        assert_eq!(skin.skin_data.height, 64);
        assert!(skin.premium);
        // Note: trusted_skin is on PlayerSkinPacket, not SerializedSkin
    }

    #[test]
    fn test_build_skull_skin_packet() {
        let skin_data = vec![128u8; 64 * 64 * 4];
        let uuid = Uuid::new_v4();

        let packet = SkullSkinManager::build_skull_skin_packet(
            uuid,
            "test_texture",
            &skin_data,
            "1.21.0",
        );

        assert_eq!(packet.uuid, uuid);
        assert!(packet.trusted_skin);
        assert!(packet.skin.skin_id.ends_with("_skull"));
    }

    #[test]
    fn test_fallback_skin_generation() {
        let skin = FallbackSkin::generate();

        // Should be 64x64 RGBA
        assert_eq!(skin.len(), 64 * 64 * 4);

        // Check that it's not all zeros
        assert!(skin.iter().any(|&b| b != 0));
    }

    #[test]
    fn test_skull_type_from_id() {
        assert_eq!(SkullType::from_id(0), Some(SkullType::Skeleton));
        assert_eq!(SkullType::from_id(3), Some(SkullType::Player));
        assert_eq!(SkullType::from_id(5), Some(SkullType::Dragon));
        assert_eq!(SkullType::from_id(10), None);
    }

    #[test]
    fn test_skull_type_custom_texture() {
        assert!(SkullType::Player.uses_custom_texture());
        assert!(!SkullType::Skeleton.uses_custom_texture());
        assert!(!SkullType::Creeper.uses_custom_texture());
    }
}
