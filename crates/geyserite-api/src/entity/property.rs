//! Entity property traits and types
//!
//! Ported from: org/geysermc/geyser/api/entity/property/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/entity/property
//!
//! Also includes property type traits from:
//! - org/geysermc/geyser/api/entity/property/type/GeyserFloatEntityProperty.java
//! - org/geysermc/geyser/api/entity/property/type/GeyserIntEntityProperty.java
//! - org/geysermc/geyser/api/entity/property/type/GeyserEnumEntityProperty.java
//! - org/geysermc/geyser/api/entity/property/type/GeyserStringEnumProperty.java
//! - org/geysermc/geyser/api/entity/property/type/GeyserBooleanEntityProperty.java

use crate::util::Identifier;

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
