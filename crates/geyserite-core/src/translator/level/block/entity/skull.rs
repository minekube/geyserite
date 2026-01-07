//! Skull block entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/SkullBlockEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/SkullBlockEntityTranslator.java
//!
//! Handles player head block entities, translating skull rotation and texture data.

use super::{BlockEntityNbtBuilder, BlockEntityTranslator, BlockEntityType};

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

            // For now, we just handle the basic skull rotation and animation
            // Full custom skull support requires:
            // 1. Parsing the profile compound for UUID and textures
            // 2. Fetching the skin from Mojang's servers
            // 3. Creating a SkullPlayerEntity to display the custom head

            // Profile handling (logged for debugging)
            if let Some(nbtx::Value::Compound(profile)) = compound.get("profile") {
                // Profile contains: id (UUID), name (String), properties (List)
                // properties[0] contains: name="textures", value=<base64 texture data>
                if let Some(nbtx::Value::String(name)) = profile.get("name") {
                    tracing::trace!("Skull profile name: {}", name);
                }
            }
        }
    }
}

/// Get the rotation value from a skull block state
///
/// For floor skulls, extracts the ROTATION_16 property (0-15)
/// Returns None for wall skulls (rotation is in facing property)
fn get_rotation_from_block_state(block_state: i32) -> Option<f32> {
    // In a full implementation, this would query the block registry
    // to get the ROTATION_16 property value from the block state
    //
    // Floor skulls use rotation 0-15 (each step is 22.5 degrees)
    // Wall skulls have their rotation built into the block model
    //
    // For now, we return None and let Bedrock use the default rotation
    // TODO: Implement proper block state property extraction
    let _ = block_state;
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

    #[test]
    fn test_translator_creation() {
        let translator = SkullBlockEntityTranslator::new();
        let mut builder = BlockEntityNbtBuilder::new(BlockEntityType::Skull, 0, 64, 0);

        // Test with no NBT
        translator.translate_tag(None, 1234, &mut builder);
    }
}
