//! Property type trait for entity properties
//!
//! Ported from: org/geysermc/geyser/entity/properties/type/PropertyType.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/properties/type/PropertyType.java

use nbtx::NbtMap;
use geyserite_api::entity::property::GeyserEntityProperty;

use super::geyser_entity_property_manager::{EntityProperty, GeyserEntityPropertyManager};

/// Property type trait that defines how entity properties are serialized and managed
///
/// This trait extends GeyserEntityProperty and adds methods for creating NBT
/// representations and managing property values.
///
/// The generic parameters are:
/// - `T`: The Rust type for the property value (e.g., i32, f32, enum variant)
/// - `NetworkRep`: The Bedrock network representation (EntityProperty)
pub trait PropertyType<T, NetworkRep>: GeyserEntityProperty<T> {
    /// Create an NBT map representation of this property definition
    fn nbt_map(&self) -> NbtMap;

    /// Get the default value for this property at the given index
    fn default_value_at(&self, index: i32) -> NetworkRep;

    /// Create a property value at the given index
    ///
    /// If value is None, returns the default value.
    fn create_value(&self, index: i32, value: Option<T>) -> NetworkRep;

    /// Convert the network representation to an EntityProperty for storage
    fn to_entity_property(&self, network_rep: NetworkRep) -> EntityProperty;

    /// Apply this property to a property manager
    ///
    /// This is the default implementation that calls `manager.add_property()`.
    /// Implementors can override this for custom behavior.
    fn apply(&self, manager: &mut GeyserEntityPropertyManager, value: T) {
        let identifier = self.identifier().to_string();
        let index = manager.get_property_index(&identifier);
        let network_rep = self.create_value(index, Some(value));
        let entity_property = self.to_entity_property(network_rep);
        manager.add_property(identifier, entity_property);
    }
}
