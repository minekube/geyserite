//! Entity property types
//!
//! Ported from: org/geysermc/geyser/entity/properties/type/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/properties/type
//!
//! Defines the different property types for Bedrock entity properties.

use std::collections::HashMap;

/// Property type enumeration
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PropertyTypeId {
    /// Float property (type 1)
    Float = 1,
    /// Boolean/Int property (type 2)
    Int = 2,
    /// Enum property (type 3)
    Enum = 3,
}

/// Float entity property for Bedrock
#[derive(Debug, Clone)]
pub struct FloatEntityProperty {
    /// Property index
    pub index: i32,
    /// Property value
    pub value: f32,
}

impl FloatEntityProperty {
    /// Create a new float property
    pub fn new(index: i32, value: f32) -> Self {
        Self { index, value }
    }
}

/// Int entity property for Bedrock (also used for booleans)
#[derive(Debug, Clone)]
pub struct IntEntityProperty {
    /// Property index
    pub index: i32,
    /// Property value
    pub value: i32,
}

impl IntEntityProperty {
    /// Create a new int property
    pub fn new(index: i32, value: i32) -> Self {
        Self { index, value }
    }

    /// Create from boolean
    pub fn from_bool(index: i32, value: bool) -> Self {
        Self {
            index,
            value: if value { 1 } else { 0 },
        }
    }
}

/// Boolean entity property definition
///
/// Ported from: org/geysermc/geyser/entity/properties/type/BooleanProperty.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/properties/type/BooleanProperty.java
#[derive(Debug, Clone)]
pub struct BooleanProperty {
    /// Property identifier
    pub identifier: String,
    /// Default value
    pub default_value: bool,
}

impl BooleanProperty {
    /// Create a new boolean property
    pub fn new(identifier: impl Into<String>, default_value: bool) -> Self {
        Self {
            identifier: identifier.into(),
            default_value,
        }
    }

    /// Create NBT map for this property definition
    pub fn to_nbt(&self) -> HashMap<String, PropertyNbtValue> {
        let mut map = HashMap::new();
        map.insert("name".to_string(), PropertyNbtValue::String(self.identifier.clone()));
        map.insert("type".to_string(), PropertyNbtValue::Int(PropertyTypeId::Int as i32));
        map
    }

    /// Get the default value as an int property
    pub fn default_value(&self, index: i32) -> IntEntityProperty {
        self.create_value(index, self.default_value)
    }

    /// Create a property value
    pub fn create_value(&self, index: i32, value: bool) -> IntEntityProperty {
        IntEntityProperty::from_bool(index, value)
    }
}

/// Float property definition
#[derive(Debug, Clone)]
pub struct FloatProperty {
    /// Property identifier
    pub identifier: String,
    /// Default value
    pub default_value: f32,
    /// Minimum value
    pub min: f32,
    /// Maximum value
    pub max: f32,
}

impl FloatProperty {
    /// Create a new float property
    pub fn new(identifier: impl Into<String>, default_value: f32, min: f32, max: f32) -> Self {
        Self {
            identifier: identifier.into(),
            default_value,
            min,
            max,
        }
    }

    /// Create NBT map for this property definition
    pub fn to_nbt(&self) -> HashMap<String, PropertyNbtValue> {
        let mut map = HashMap::new();
        map.insert("name".to_string(), PropertyNbtValue::String(self.identifier.clone()));
        map.insert("type".to_string(), PropertyNbtValue::Int(PropertyTypeId::Float as i32));
        map.insert("min".to_string(), PropertyNbtValue::Float(self.min));
        map.insert("max".to_string(), PropertyNbtValue::Float(self.max));
        map
    }

    /// Get the default value as a float property
    pub fn default_value(&self, index: i32) -> FloatEntityProperty {
        self.create_value(index, self.default_value)
    }

    /// Create a property value (clamped to range)
    pub fn create_value(&self, index: i32, value: f32) -> FloatEntityProperty {
        let clamped = value.clamp(self.min, self.max);
        FloatEntityProperty::new(index, clamped)
    }
}

/// Enum property definition
#[derive(Debug, Clone)]
pub struct EnumProperty {
    /// Property identifier
    pub identifier: String,
    /// Default value index
    pub default_index: i32,
    /// Enum values
    pub values: Vec<String>,
}

impl EnumProperty {
    /// Create a new enum property
    pub fn new(identifier: impl Into<String>, default_index: i32, values: Vec<String>) -> Self {
        Self {
            identifier: identifier.into(),
            default_index,
            values,
        }
    }

    /// Create NBT map for this property definition
    pub fn to_nbt(&self) -> HashMap<String, PropertyNbtValue> {
        let mut map = HashMap::new();
        map.insert("name".to_string(), PropertyNbtValue::String(self.identifier.clone()));
        map.insert("type".to_string(), PropertyNbtValue::Int(PropertyTypeId::Enum as i32));
        map.insert("values".to_string(), PropertyNbtValue::StringList(self.values.clone()));
        map
    }

    /// Get the default value as an int property
    pub fn default_value(&self, index: i32) -> IntEntityProperty {
        IntEntityProperty::new(index, self.default_index)
    }

    /// Create a property value by enum value name
    pub fn create_value(&self, index: i32, value: &str) -> IntEntityProperty {
        let enum_index = self.values.iter()
            .position(|v| v == value)
            .map(|i| i as i32)
            .unwrap_or(self.default_index);
        IntEntityProperty::new(index, enum_index)
    }

    /// Create a property value by enum index
    pub fn create_value_by_index(&self, property_index: i32, enum_index: i32) -> IntEntityProperty {
        let safe_index = if enum_index >= 0 && (enum_index as usize) < self.values.len() {
            enum_index
        } else {
            self.default_index
        };
        IntEntityProperty::new(property_index, safe_index)
    }
}

/// NBT value types for property definitions
#[derive(Debug, Clone)]
pub enum PropertyNbtValue {
    Int(i32),
    Float(f32),
    String(String),
    StringList(Vec<String>),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_boolean_property() {
        let prop = BooleanProperty::new("is_charging", false);
        
        let default = prop.default_value(0);
        assert_eq!(default.value, 0);
        
        let true_val = prop.create_value(0, true);
        assert_eq!(true_val.value, 1);
    }

    #[test]
    fn test_float_property() {
        let prop = FloatProperty::new("damage", 0.0, 0.0, 100.0);
        
        let clamped = prop.create_value(0, 150.0);
        assert_eq!(clamped.value, 100.0);
        
        let normal = prop.create_value(0, 50.0);
        assert_eq!(normal.value, 50.0);
    }

    #[test]
    fn test_enum_property() {
        let prop = EnumProperty::new("variant", 0, vec![
            "red".to_string(),
            "green".to_string(),
            "blue".to_string(),
        ]);
        
        let green = prop.create_value(0, "green");
        assert_eq!(green.value, 1);
        
        let unknown = prop.create_value(0, "purple");
        assert_eq!(unknown.value, 0); // Default
    }
}
