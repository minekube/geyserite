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
