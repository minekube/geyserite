//! Geyser enum entity property
//!
//! Ported from: org/geysermc/geyser/entity/properties/type/GeyserEnumEntityProperty.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/properties/type/GeyserEnumEntityProperty.java

/// Geyser enum entity property
///
/// Ported from: org/geysermc/geyser/entity/properties/type/GeyserEnumEntityProperty.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/properties/type/GeyserEnumEntityProperty.java
#[derive(Debug, Clone)]
pub struct GeyserEnumEntityProperty {
    pub identifier: String,
    pub values: Vec<String>,
    pub default_value: i32,
}

impl GeyserEnumEntityProperty {
    pub fn new(identifier: String, values: Vec<String>, default_value: i32) -> Self {
        Self {
            identifier,
            values,
            default_value,
        }
    }
}
