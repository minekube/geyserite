//! Geyser custom block property implementation
//!
//! Ported from: org/geysermc/geyser/level/block/GeyserCustomBlockProperty.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/GeyserCustomBlockProperty.java

use geyserite_api::block::custom::property::{PropertyType, PropertyValue};

/// Custom block property implementation
#[derive(Debug, Clone)]
pub struct GeyserCustomBlockProperty {
    name: String,
    values: Vec<PropertyValue>,
    property_type: PropertyType,
}

impl GeyserCustomBlockProperty {
    pub fn new(name: String, values: Vec<PropertyValue>, property_type: PropertyType) -> Self {
        Self {
            name,
            values,
            property_type,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn values(&self) -> &[PropertyValue] {
        &self.values
    }

    pub fn property_type(&self) -> PropertyType {
        self.property_type
    }
}
