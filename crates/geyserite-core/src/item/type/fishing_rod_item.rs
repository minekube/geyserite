//! Fishing rod item type
//!
//! Ported from: org/geysermc/geyser/item/type/FishingRodItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/FishingRodItem.java

/// Fishing rod item - fixes damage inconsistency between Java and Bedrock
///
/// Bedrock fishing rods have 6x the durability of Java fishing rods.
/// When translating item damage, we multiply by 6.
#[derive(Debug, Clone)]
pub struct FishingRodItem {
    java_identifier: String,
}

impl FishingRodItem {
    pub fn new(java_identifier: String) -> Self {
        Self { java_identifier }
    }

    /// Get the Java identifier
    pub fn java_identifier(&self) -> &str {
        &self.java_identifier
    }

    /// Convert Java fishing rod damage to Bedrock damage
    ///
    /// Bedrock fishing rods have 6x the durability of Java
    pub fn get_bedrock_damage(java_damage: i32) -> i32 {
        java_damage * 6
    }
}
