//! Entity utility functions
//!
//! Ported from: org/geysermc/geyser/util/EntityUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/EntityUtils.java

/// Utility functions for entity operations
pub struct EntityUtils;

impl EntityUtils {
    /// Converts Java entity ID to Bedrock entity ID
    pub fn to_bedrock_id(_java_id: i32) -> i64 {
        // TODO: Generate unique Bedrock entity ID
        0
    }

    /// Gets entity type by identifier
    pub fn get_entity_type(_identifier: &str) -> Option<String> {
        // TODO: Look up entity type from registry
        None
    }

    /// Checks if entity is a living entity
    pub fn is_living_entity(_entity_type: &str) -> bool {
        // TODO: Check if entity type extends LivingEntity
        false
    }

    /// Calculates entity bounding box
    pub fn get_bounding_box(_entity_type: &str) -> (f32, f32, f32) {
        // TODO: Look up bounding box dimensions from entity definition
        (0.0, 0.0, 0.0)
    }
}
