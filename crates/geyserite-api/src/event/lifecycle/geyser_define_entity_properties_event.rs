//! Lifecycle event for registering Bedrock entity properties.
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserDefineEntityPropertiesEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserDefineEntityPropertiesEvent.java

use std::sync::Arc;

use crate::{EntityPropertyDescriptor, Event, Identifier};

/// Registry used only while Geyser is defining entity properties at startup.
pub trait EntityPropertyRegistrar: Send + Sync {
    fn properties(&self, entity_identifier: &Identifier) -> Vec<EntityPropertyDescriptor>;
    fn register_property(
        &self,
        entity_identifier: &Identifier,
        property: EntityPropertyDescriptor,
    ) -> Result<EntityPropertyDescriptor, String>;
}

/// Fired after entity definitions are registered and before their properties
/// become immutable. Returned descriptors retain the property's complete
/// validation domain and are stable handles for later updates.
pub struct GeyserDefineEntityPropertiesEvent {
    registrar: Arc<dyn EntityPropertyRegistrar>,
}

impl GeyserDefineEntityPropertiesEvent {
    pub fn new(registrar: Arc<dyn EntityPropertyRegistrar>) -> Self {
        Self { registrar }
    }

    pub fn properties(&self, entity_identifier: &Identifier) -> Vec<EntityPropertyDescriptor> {
        self.registrar.properties(entity_identifier)
    }

    pub fn register_float_property(
        &mut self,
        entity_identifier: &Identifier,
        property_identifier: Identifier,
        min: f32,
        max: f32,
        default: Option<f32>,
    ) -> Result<EntityPropertyDescriptor, String> {
        if min > max {
            return Err(format!("property {property_identifier} has min greater than max"));
        }
        let default = default.unwrap_or(min);
        if !(min..=max).contains(&default) {
            return Err(format!("property {property_identifier} has a default outside its range"));
        }
        self.register(
            EntityPropertyDescriptor::Float { identifier: property_identifier, default, min, max },
            entity_identifier,
        )
    }

    pub fn register_integer_property(
        &mut self,
        entity_identifier: &Identifier,
        property_identifier: Identifier,
        min: i32,
        max: i32,
        default: Option<i32>,
    ) -> Result<EntityPropertyDescriptor, String> {
        if min > max {
            return Err(format!("property {property_identifier} has min greater than max"));
        }
        let default = default.unwrap_or(min);
        if !(min..=max).contains(&default) {
            return Err(format!("property {property_identifier} has a default outside its range"));
        }
        self.register(
            EntityPropertyDescriptor::Int { identifier: property_identifier, default, min, max },
            entity_identifier,
        )
    }

    pub fn register_boolean_property(
        &mut self,
        entity_identifier: &Identifier,
        property_identifier: Identifier,
        default: bool,
    ) -> Result<EntityPropertyDescriptor, String> {
        self.register(EntityPropertyDescriptor::Boolean { identifier: property_identifier, default }, entity_identifier)
    }

    pub fn register_enum_property(
        &mut self,
        entity_identifier: &Identifier,
        property_identifier: Identifier,
        values: Vec<String>,
        default: Option<String>,
    ) -> Result<EntityPropertyDescriptor, String> {
        if values.is_empty() {
            return Err(format!("property {property_identifier} has no enum values"));
        }
        let default = default.unwrap_or_else(|| values[0].clone());
        if !values.contains(&default) {
            return Err(format!("property {property_identifier} has a default outside its enum domain"));
        }
        self.register(
            EntityPropertyDescriptor::Enum { identifier: property_identifier, default, values },
            entity_identifier,
        )
    }

    fn register(
        &self,
        property: EntityPropertyDescriptor,
        entity_identifier: &Identifier,
    ) -> Result<EntityPropertyDescriptor, String> {
        self.registrar.register_property(entity_identifier, property)
    }
}

impl Event for GeyserDefineEntityPropertiesEvent {}
