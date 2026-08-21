//! Entity property traits and types
//!
//! Ported from:
//! - org/geysermc/geyser/api/entity/property/GeyserEntityProperty.java
//! - org/geysermc/geyser/api/entity/property/BatchPropertyUpdater.java
//! - org/geysermc/geyser/api/entity/property/type/GeyserFloatEntityProperty.java
//! - org/geysermc/geyser/api/entity/property/type/GeyserIntEntityProperty.java
//! - org/geysermc/geyser/api/entity/property/type/GeyserEnumEntityProperty.java
//! - org/geysermc/geyser/api/entity/property/type/GeyserStringEnumProperty.java
//! - org/geysermc/geyser/api/entity/property/type/GeyserBooleanEntityProperty.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/entity/property

use crate::util::Identifier;

/// Object-safe, complete description of a registered entity property.
///
/// Java can retain heterogeneous `GeyserEntityProperty<?>` instances in one
/// list. This enum is the Rust equivalent: it keeps default values, numeric
/// bounds, and enum domains instead of reducing a definition to identifiers.
#[derive(Debug, Clone, PartialEq)]
pub enum EntityPropertyDescriptor {
    Boolean {
        identifier: Identifier,
        default: bool,
    },
    Int {
        identifier: Identifier,
        default: i32,
        min: i32,
        max: i32,
    },
    Float {
        identifier: Identifier,
        default: f32,
        min: f32,
        max: f32,
    },
    Enum {
        identifier: Identifier,
        default: String,
        values: Vec<String>,
    },
}

impl EntityPropertyDescriptor {
    pub fn identifier(&self) -> &Identifier {
        match self {
            Self::Boolean { identifier, .. }
            | Self::Int { identifier, .. }
            | Self::Float { identifier, .. }
            | Self::Enum { identifier, .. } => identifier,
        }
    }

    /// Validates a value exactly against the definition's value domain.
    pub fn accepts(&self, value: &EntityPropertyValue) -> bool {
        match (self, value) {
            (Self::Boolean { .. }, EntityPropertyValue::Boolean(_)) => true,
            (Self::Int { min, max, .. }, EntityPropertyValue::Int(value)) => {
                (*min..=*max).contains(value)
            }
            (Self::Float { min, max, .. }, EntityPropertyValue::Float(value)) => {
                value >= min && value <= max
            }
            (Self::Enum { values, .. }, EntityPropertyValue::Enum(value)) => values.contains(value),
            _ => false,
        }
    }

    pub fn default_value(&self) -> EntityPropertyValue {
        match self {
            Self::Boolean { default, .. } => EntityPropertyValue::Boolean(*default),
            Self::Int { default, .. } => EntityPropertyValue::Int(*default),
            Self::Float { default, .. } => EntityPropertyValue::Float(*default),
            Self::Enum { default, .. } => EntityPropertyValue::Enum(default.clone()),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum EntityPropertyValue {
    Boolean(bool),
    Int(i32),
    Float(f32),
    Enum(String),
}

/// Represents a property that can be attached to an entity.
///
/// Entity properties are used to describe metadata about an entity, such as
/// integers, floats, booleans, or enums.
///
/// See [Official documentation](https://learn.microsoft.com/en-us/minecraft/creator/documents/introductiontoentityproperties?view=minecraft-bedrock-stable#number-of-entity-properties-per-entity-type)
/// for more information.
pub trait GeyserEntityProperty<T> {
    /// Gets the unique name of this property.
    ///
    /// Custom properties cannot use the vanilla namespace
    /// to avoid collisions with vanilla entity properties.
    ///
    /// # Returns
    /// The property identifier
    fn identifier(&self) -> &Identifier;

    /// Gets the default value of this property which
    /// is set upon spawning entities.
    ///
    /// # Returns
    /// The default value of this property
    fn default_value(&self) -> T;
}

/// Represents a float-backed entity property with inclusive bounds.
///
/// Values associated with this property must be always within the `[min, max]` bounds.
///
/// Ported from: org/geysermc/geyser/api/entity/property/type/GeyserFloatEntityProperty.java
pub trait GeyserFloatEntityProperty: GeyserEntityProperty<f32> {
    /// The inclusive lower bound for this property
    fn min(&self) -> f32;

    /// The inclusive upper bound for this property
    fn max(&self) -> f32;
}

/// Represents an int-backed entity property with inclusive bounds.
///
/// Values must be always within the `[min, max]` bounds.
///
/// **Note:** Molang evaluation uses floats under the hood; very large integers can lose precision.
/// Prefer keeping values in a practical range to avoid rounding issues.
///
/// Ported from: org/geysermc/geyser/api/entity/property/type/GeyserIntEntityProperty.java
pub trait GeyserIntEntityProperty: GeyserEntityProperty<i32> {
    /// The inclusive lower bound for this property
    fn min(&self) -> i32;

    /// The inclusive upper bound for this property
    fn max(&self) -> i32;
}

/// Represents a boolean-backed entity property.
///
/// Ported from: org/geysermc/geyser/api/entity/property/type/GeyserBooleanEntityProperty.java
pub trait GeyserBooleanEntityProperty: GeyserEntityProperty<bool> {}

/// Represents a Java enum-backed enum property.
///
/// **Limitations:**
/// - Cannot have more than 16 values
/// - Enum names cannot be longer than 32 chars
/// - Names must start with a letter and may contain numbers and underscores
///
/// Ported from: org/geysermc/geyser/api/entity/property/type/GeyserEnumEntityProperty.java
pub trait GeyserEnumEntityProperty<E>: GeyserEntityProperty<E>
where
    E: Clone,
{
}

/// Represents a string-backed enum property.
///
/// **Limitations:**
/// - Cannot have more than 16 values
/// - Value names cannot be longer than 32 chars
/// - Names must start with a letter and may contain numbers and underscores
///
/// Ported from: org/geysermc/geyser/api/entity/property/type/GeyserStringEnumProperty.java
pub trait GeyserStringEnumProperty: GeyserEntityProperty<String> {
    /// Get an unmodifiable list of all registered values
    fn values(&self) -> &[String];
}

/// Collects property changes to be applied as a single, batched update to an entity.
///
/// **Notes:**
/// - Passing `None` as a value resets the property to its default.
/// - Numeric properties must be within declared ranges; enum properties must use an allowed value.
/// - Multiple updates to the same property within a single batch will result in the last value being applied.
/// - The updater is short-lived and should not be retained outside the batching callback.
///
/// **Example:**
/// ```rust,ignore
/// entity.update_properties_batched(|updater| {
///     updater.update(SOME_FLOAT_PROPERTY, Some(0.15));
///     updater.update(SOME_BOOLEAN_PROPERTY, Some(true));
///     updater.update(SOME_INT_PROPERTY, None); // reset to default
/// });
/// ```
///
/// Ported from: org/geysermc/geyser/api/entity/property/BatchPropertyUpdater.java
pub trait BatchPropertyUpdater {
    /// Queues an update for the given property within the current batch.
    ///
    /// If `value` is `None`, the property will be reset to its default value
    /// as declared when the property was registered during the GeyserDefineEntityPropertiesEvent.
    ///
    /// # Arguments
    /// * `property` - A GeyserEntityProperty registered for the target entity type
    /// * `value` - The new value, or `None` to reset to the default
    fn update<T>(&mut self, property: &dyn GeyserEntityProperty<T>, value: Option<T>);
}
