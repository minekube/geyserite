//! Skull block entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/SkullBlockEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/SkullBlockEntityTranslator.java
//!
//! Handles player head block entities, translating skull rotation and texture data.

use super::{BlockEntityNbtBuilder, BlockEntityTranslator};

/// Translator for skull/player head block entities
pub struct SkullBlockEntityTranslator;

impl BlockEntityTranslator for SkullBlockEntityTranslator {
    fn translate_tag(
        &self,
        java_nbt: Option<&nbtx::Value>,
        block_state: i32,
        builder: &mut BlockEntityNbtBuilder,
    ) {
        // Handle rotation from block state
        // Skulls on the ground have ROTATION_16 property (0-15, each representing 22.5 degrees)
        // Wall skulls have their rotation in the block state facing property instead
        if let Some(rotation) = get_rotation_from_block_state(block_state) {
            builder.put_float("Rotation", rotation * 22.5);
        }

        if let Some(nbtx::Value::Compound(compound)) = java_nbt {
            // Check if powered (for dragon head animation)
            if let Some(nbtx::Value::Byte(powered)) = compound.get("powered") {
                if *powered != 0 {
                    builder.put_bool("MouthMoving", true);
                }
            }

            // Note: Custom skull textures require SkullCache integration
            // The profile data contains the skin texture URL that Bedrock needs
            // to display custom player heads as entities

            // Current: Basic skull rotation and animation are handled
            // Custom skull textures require SkullCache integration:
            // 1. Parse profile compound for UUID and textures
            // 2. Fetch skin from Mojang's servers
            // 3. Create SkullPlayerEntity to display custom head

            // Profile handling (logged for debugging)
            if let Some(nbtx::Value::Compound(profile)) = compound.get("profile") {
                // Profile contains: id (UUID), name (String), properties (List)
                // properties[0] contains: name="textures", value=<base64 texture data>
                if let Some(nbtx::Value::String(name)) = profile.get("name") {
                    log_skull_profile(name.len());
                }
            }
        }
    }
}

pub(crate) fn log_skull_profile(profile_name_len: usize) {
    tracing::trace!("Skull profile received (profile_name_len={profile_name_len}, content=redacted)");
}

/// Get the rotation value from a skull block state
///
/// For floor skulls, extracts the ROTATION_16 property (0-15)
/// Returns None for wall skulls (rotation is in facing property)
fn get_rotation_from_block_state(block_state: i32) -> Option<f32> {
    use crate::registry::BlockRegistries;

    // Try to get the block mapping from the registry
    if let Some(mappings) = BlockRegistries::get_default_mappings() {
        if let Some(mapping) = mappings.get_by_java_id(block_state) {
            // Check if this is a floor skull (not a wall skull)
            // Wall skulls have "wall" in their identifier
            if mapping.identifier.contains("wall") {
                return None;
            }

            // Parse rotation from identifier if it contains block state properties
            // Format: "minecraft:player_head[rotation=5]"
            return parse_rotation_from_identifier(&mapping.identifier);
        }
    }

    // Fallback: Try to extract rotation from block state ID directly
    // Skull blocks have 16 rotation states (0-15)
    // The rotation is typically encoded in the lower bits of the block state
    extract_skull_rotation_from_state_id(block_state)
}

/// Parse rotation property from a block state identifier string
///
/// Handles format like "minecraft:player_head[rotation=5]"
fn parse_rotation_from_identifier(identifier: &str) -> Option<f32> {
    // Look for [rotation=X] pattern
    if let Some(start) = identifier.find("[rotation=") {
        let after_eq = start + "[rotation=".len();
        if let Some(end) = identifier[after_eq..].find(|c: char| c == ',' || c == ']') {
            if let Ok(rotation) = identifier[after_eq..after_eq + end].parse::<i32>() {
                if rotation >= 0 && rotation <= 15 {
                    return Some(rotation as f32);
                }
            }
        }
    }
    None
}

/// Extract skull rotation from block state ID
///
/// Skull floor blocks have rotation values 0-15 encoded in the state.
/// This is a fallback method when the block registry identifier isn't available.
fn extract_skull_rotation_from_state_id(block_state: i32) -> Option<f32> {
    // Known skull block state ID ranges (these may vary by Minecraft version)
    // This is a simplified implementation - a full implementation would
    // use version-specific block state mappings
    //
    // Floor skull types each have 16 states for rotation (0-15)
    // The rotation is typically the lowest bits of the offset within that range

    // Skull types and their approximate base IDs (1.20.x):
    // - skeleton_skull: base + rotation (0-15)
    // - wither_skeleton_skull: base + rotation (0-15)
    // - zombie_head: base + rotation (0-15)
    // - player_head: base + rotation (0-15)
    // - creeper_head: base + rotation (0-15)
    // - dragon_head: base + rotation (0-15)
    // - piglin_head: base + rotation (0-15)

    // For now, if block_state is in a reasonable range, try to extract rotation
    // This works because floor skulls typically have 16 consecutive states
    if block_state > 0 {
        // Assume rotation is in the lower 4 bits (mod 16)
        let potential_rotation = block_state % 16;
        if potential_rotation >= 0 && potential_rotation <= 15 {
            return Some(potential_rotation as f32);
        }
    }

    None
}

impl SkullBlockEntityTranslator {
    /// Create a new skull translator
    pub fn new() -> Self {
        Self
    }
}

impl Default for SkullBlockEntityTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::BlockEntityType;

    #[test]
    fn test_translator_creation() {
        let translator = SkullBlockEntityTranslator::new();
        let mut builder = BlockEntityNbtBuilder::new(BlockEntityType::Skull, 0, 64, 0);

        // Test with no NBT
        translator.translate_tag(None, 1234, &mut builder);
    }

    #[test]
    fn test_parse_rotation_from_identifier() {
        // Test valid rotation values
        assert_eq!(parse_rotation_from_identifier("minecraft:player_head[rotation=0]"), Some(0.0));
        assert_eq!(parse_rotation_from_identifier("minecraft:player_head[rotation=8]"), Some(8.0));
        assert_eq!(parse_rotation_from_identifier("minecraft:player_head[rotation=15]"), Some(15.0));

        // Test with other properties
        assert_eq!(
            parse_rotation_from_identifier("minecraft:player_head[rotation=5,powered=true]"),
            Some(5.0)
        );

        // Test wall skulls (no rotation property)
        assert_eq!(parse_rotation_from_identifier("minecraft:player_wall_head[facing=north]"), None);

        // Test invalid values
        assert_eq!(parse_rotation_from_identifier("minecraft:player_head"), None);
        assert_eq!(parse_rotation_from_identifier("minecraft:player_head[rotation=16]"), None);
        assert_eq!(parse_rotation_from_identifier("minecraft:player_head[rotation=-1]"), None);
    }

    #[test]
    fn test_extract_skull_rotation_from_state_id() {
        // Rotation should be extracted from lower bits
        assert_eq!(extract_skull_rotation_from_state_id(100), Some(4.0)); // 100 % 16 = 4
        assert_eq!(extract_skull_rotation_from_state_id(112), Some(0.0)); // 112 % 16 = 0
        assert_eq!(extract_skull_rotation_from_state_id(127), Some(15.0)); // 127 % 16 = 15

        // Edge cases
        assert_eq!(extract_skull_rotation_from_state_id(0), None);
        assert_eq!(extract_skull_rotation_from_state_id(1), Some(1.0));
    }

    #[test]
    fn test_powered_dragon_head() {
        use std::collections::HashMap;

        let translator = SkullBlockEntityTranslator::new();
        let mut builder = BlockEntityNbtBuilder::new(BlockEntityType::Skull, 0, 64, 0);

        // Create NBT with powered=true
        let mut compound = HashMap::new();
        compound.insert("powered".to_string(), nbtx::Value::Byte(1));

        translator.translate_tag(Some(&nbtx::Value::Compound(compound)), 1234, &mut builder);

        // Check that MouthMoving was set
        let has_mouth_moving = builder.fields.iter().any(|(name, _)| name == "MouthMoving");
        assert!(has_mouth_moving, "MouthMoving field should be set for powered dragon head");
    }
}
