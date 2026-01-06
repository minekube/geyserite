//! Dimension utility functions
//!
//! Ported from: org/geysermc/geyser/util/DimensionUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/DimensionUtils.java
//!
//! Utilities for converting between Java and Bedrock dimension IDs.

use crate::level::bedrock_dimension::{
    bedrock_nether_id, is_custom_bedrock_nether_id, BedrockDimension, END_ID, NETHER_IDENTIFIER,
    OVERWORLD_ID,
};

/// Fog ID for the Nether
pub const BEDROCK_FOG_HELL: &str = "minecraft:fog_hell";

/// Map the Java edition dimension identifier to Bedrock edition dimension ID
///
/// # Arguments
/// * `java_dimension` - Java dimension identifier (e.g., "minecraft:the_nether")
///
/// # Returns
/// Bedrock edition dimension ID
pub fn java_to_bedrock(java_dimension: &str) -> i32 {
    match java_dimension {
        NETHER_IDENTIFIER => bedrock_nether_id(),
        "minecraft:the_end" => END_ID,
        _ => OVERWORLD_ID,
    }
}

/// Gets the fake, temporary dimension we send clients to so we aren't switching
/// to the same dimension without an additional dimension switch.
///
/// # Arguments
/// * `current_bedrock_dimension` - The current dimension of the player
/// * `new_bedrock_dimension` - The new dimension that the player will be transferred to
///
/// # Returns
/// The Bedrock fake dimension to transfer to
pub fn get_temporary_dimension(current_bedrock_dimension: i32, new_bedrock_dimension: i32) -> i32 {
    if is_custom_bedrock_nether_id() {
        // Prevents rare instances of Bedrock locking up
        if new_bedrock_dimension == END_ID {
            OVERWORLD_ID
        } else {
            END_ID
        }
    } else {
        // Check current Bedrock dimension and not just the Java dimension.
        // Fixes rare instances like https://github.com/GeyserMC/Geyser/issues/3161
        if current_bedrock_dimension == OVERWORLD_ID {
            BedrockDimension::THE_NETHER.bedrock_id()
        } else {
            OVERWORLD_ID
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_java_to_bedrock_overworld() {
        assert_eq!(java_to_bedrock("minecraft:overworld"), OVERWORLD_ID);
    }

    #[test]
    fn test_java_to_bedrock_end() {
        assert_eq!(java_to_bedrock("minecraft:the_end"), END_ID);
    }

    #[test]
    fn test_java_to_bedrock_unknown() {
        assert_eq!(java_to_bedrock("minecraft:custom_dim"), OVERWORLD_ID);
    }
}
