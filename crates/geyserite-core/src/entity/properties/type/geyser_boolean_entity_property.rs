//! Geyser boolean entity property
//!
//! Ported from: org/geysermc/geyser/entity/properties/type/GeyserBooleanEntityProperty.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/properties/type/GeyserBooleanEntityProperty.java

/// Geyser boolean entity property
///
/// Ported from: org/geysermc/geyser/entity/properties/type/GeyserBooleanEntityProperty.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/properties/type/GeyserBooleanEntityProperty.java
#[derive(Debug, Clone)]
pub struct GeyserBooleanEntityProperty {
    pub identifier: String,
    pub value: bool,
}

impl GeyserBooleanEntityProperty {
    pub fn new(identifier: String, value: bool) -> Self {
        Self { identifier, value }
    }
}
