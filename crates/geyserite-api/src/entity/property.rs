//! Entity property traits and types
//!
//! Ported from: org/geysermc/geyser/api/entity/property/GeyserEntityProperty.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/entity/property/GeyserEntityProperty.java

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
