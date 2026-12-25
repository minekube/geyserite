//! Custom block properties
//!
//! Ported from: org/geysermc/geyser/api/block/custom/property/CustomBlockProperty.java
//! Ported from: org/geysermc/geyser/api/block/custom/property/PropertyType.java
//! Ported from: org/geysermc/geyser/level/block/GeyserCustomBlockProperty.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/block/custom/property

/// Property type for custom block properties
///
/// Ported from: org/geysermc/geyser/api/block/custom/property/PropertyType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropertyType {
    Boolean,
    Integer,
    String,
}

impl PropertyType {
    pub fn boolean_prop() -> Self {
        PropertyType::Boolean
    }

    pub fn integer_prop() -> Self {
        PropertyType::Integer
    }

    pub fn string_prop() -> Self {
        PropertyType::String
    }
}

/// Property value that can be boolean, integer, or string
#[derive(Debug, Clone, PartialEq)]
pub enum PropertyValue {
    Boolean(u8), // Stored as byte like in Java
    Integer(i32),
    String(String),
}

/// Custom block property
///
/// Ported from: org/geysermc/geyser/api/block/custom/property/CustomBlockProperty.java
#[derive(Debug, Clone)]
pub struct CustomBlockProperty {
    name: String,
    values: Vec<PropertyValue>,
    property_type: PropertyType,
}

impl CustomBlockProperty {
    pub fn new(name: String, values: Vec<PropertyValue>, property_type: PropertyType) -> Self {
        Self {
            name,
            values,
            property_type,
        }
    }

    /// Gets the name of the property
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Gets the values of the property
    pub fn values(&self) -> &[PropertyValue] {
        &self.values
    }

    /// Gets the type of the property
    pub fn property_type(&self) -> PropertyType {
        self.property_type
    }
}
