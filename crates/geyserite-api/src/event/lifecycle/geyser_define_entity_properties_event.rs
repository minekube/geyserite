//! Event for defining custom entity properties
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserDefineEntityPropertiesEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserDefineEntityPropertiesEvent.java

/// Event allowing custom entity properties to be registered for entity types
///
/// Fired during Geyser initialization to allow extensions to register custom
/// entity properties that can be attached to entities.
///
/// Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserDefineEntityPropertiesEvent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserDefineEntityPropertiesEvent.java
pub trait GeyserDefineEntityPropertiesEvent {
    /// Register a float property for an entity type
    ///
    /// # Parameters
    /// - `entity_type`: The entity type identifier (e.g., "minecraft:zombie")
    /// - `property_id`: Unique identifier for this property (namespace:path format)
    /// - `default_value`: Default value when entity spawns
    /// - `min`: Minimum allowed value (inclusive)
    /// - `max`: Maximum allowed value (inclusive)
    fn register_float_property(
        &mut self,
        entity_type: &str,
        property_id: &str,
        default_value: f32,
        min: f32,
        max: f32,
    );

    /// Register an integer property for an entity type
    ///
    /// # Parameters
    /// - `entity_type`: The entity type identifier (e.g., "minecraft:zombie")
    /// - `property_id`: Unique identifier for this property (namespace:path format)
    /// - `default_value`: Default value when entity spawns
    /// - `min`: Minimum allowed value (inclusive)
    /// - `max`: Maximum allowed value (inclusive)
    fn register_int_property(
        &mut self,
        entity_type: &str,
        property_id: &str,
        default_value: i32,
        min: i32,
        max: i32,
    );

    /// Register a boolean property for an entity type
    ///
    /// # Parameters
    /// - `entity_type`: The entity type identifier (e.g., "minecraft:zombie")
    /// - `property_id`: Unique identifier for this property (namespace:path format)
    /// - `default_value`: Default value when entity spawns
    fn register_boolean_property(
        &mut self,
        entity_type: &str,
        property_id: &str,
        default_value: bool,
    );
}
