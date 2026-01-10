//! Property type trait for entity properties
//!
//! Ported from: org/geysermc/geyser/entity/properties/type/PropertyType.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/properties/type/PropertyType.java

use nbtx::NbtMap;
use geyserite_api::entity::property::GeyserEntityProperty;

/// Property type trait that defines how entity properties are serialized and managed
///
/// This trait extends GeyserEntityProperty and adds methods for creating NBT
/// representations and managing property values.
pub trait PropertyType<T, NetworkRep>: GeyserEntityProperty<T> {
    /// Create an NBT map representation of this property definition
    fn nbt_map(&self) -> NbtMap;

    /// Get the default value for this property at the given index
    fn default_value_at(&self, index: i32) -> NetworkRep;

    /// Create a property value at the given index
    ///
    /// If value is None, returns the default value.
    fn create_value(&self, index: i32, value: Option<T>) -> NetworkRep;

    /// Apply this property to a property manager (default implementation calls addProperty)
    ///
    /// Note: This requires GeyserEntityPropertyManager which we'll implement separately
    /// For now, this is a placeholder that will be properly implemented when the manager exists
    #[allow(unused_variables)]
    fn apply(&self, manager: &mut dyn std::any::Any, value: T) {
        // TODO: Implement when GeyserEntityPropertyManager is ported
        // manager.add_property(self, value);
    }
}
