//! Thread-safe entity metadata and override state.
//!
//! Ported from: org/geysermc/geyser/entity/GeyserEntityDataManager.java
//! Ported from: org/geysermc/geyser/entity/properties/GeyserEntityPropertyManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/8f6a9d20b/core/src/main/java/org/geysermc/geyser/entity/GeyserEntityDataManager.java

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use parking_lot::RwLock;

use bedrock_protocol_rs::packet::{EntityFloatProperty, EntityIntProperty};
use bedrock_protocol_rs::types::{EntityDataMap, EntityDataValue};
use geyserite_api::{EntityPropertyDescriptor, EntityPropertyUpdate, EntityPropertyValue, Identifier};

use super::data_behavior::TRACKED;

/// Separates server-provided metadata from API overrides while preserving the
/// latest effective value sent to Bedrock.
///
/// Which data can be overridden is the same for all entities, see [`TRACKED`].
#[derive(Default)]
pub struct GeyserEntityDataManager {
    /// The latest server-provided value of everything that was ever set.
    values: RwLock<HashMap<u32, EntityDataValue>>,
    overrides: RwLock<HashMap<u32, EntityDataValue>>,
    /// What Bedrock was not told yet.
    dirty: RwLock<HashSet<u32>>,
    /// Most entities have none
    properties: RwLock<Option<Box<Properties>>>,
}

impl GeyserEntityDataManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores a server value and queues the API override, if active, as the
    /// effective Bedrock value. This is Java's `put` behavior.
    pub fn put(&self, id: u32, value: EntityDataValue) {
        self.values.write().insert(id, value);
        self.dirty.write().insert(id);
    }

    /// Forgets everything the server sent. The overrides of extensions stay.
    pub fn reset_values(&self) {
        self.values.write().clear();
        *self.dirty.write() = self.overrides.read().keys().copied().collect();
    }

    /// Updates an API override; `None` restores the most recently received
    /// server value. Only explicitly tracked metadata can be overridden.
    pub fn update_override(
        &self,
        id: u32,
        value: Option<EntityDataValue>,
    ) -> Result<(), EntityDataManagerError> {
        check_tracked(id)?;
        match value {
            Some(value) => {
                self.overrides.write().insert(id, value);
                self.dirty.write().insert(id);
            }
            None => {
                self.overrides.write().remove(&id);
                if self.values.read().contains_key(&id) {
                    self.dirty.write().insert(id);
                }
            }
        }
        Ok(())
    }

    pub fn value(&self, id: u32) -> Result<Option<EntityDataValue>, EntityDataManagerError> {
        check_tracked(id)?;
        Ok(self.get(id))
    }

    pub fn override_value(
        &self,
        id: u32,
    ) -> Result<Option<EntityDataValue>, EntityDataManagerError> {
        check_tracked(id)?;
        Ok(self.overrides.read().get(&id).cloned())
    }

    /// The value without an override
    pub fn own_value(&self, id: u32) -> Option<EntityDataValue> {
        self.values.read().get(&id).cloned()
    }

    /// Reads the current effective value for arbitrary entity-specific data.
    pub fn get(&self, id: u32) -> Option<EntityDataValue> {
        let overridden = self.overrides.read().get(&id).cloned();
        overridden.or_else(|| self.values.read().get(&id).cloned())
    }

    /// Adds every value, sent or not.
    pub fn apply_all(&self, map: &mut EntityDataMap) {
        map.entries.extend(self.values.read().clone());
        map.entries.extend(self.overrides.read().clone());
    }

    /// Adds the values Bedrock was not told yet, and forgets that they were pending.
    pub fn apply(&self, map: &mut EntityDataMap) {
        for id in std::mem::take(&mut *self.dirty.write()) {
            if let Some(value) = self.get(id) {
                map.entries.insert(id, value);
            }
        }
    }

    pub fn has_entries(&self) -> bool {
        !self.dirty.read().is_empty()
    }

    /// Registers the complete property descriptors declared by an entity
    /// definition and seeds each current value with its Java-defined default.
    pub fn register_properties(&self, definitions: Arc<[EntityPropertyDescriptor]>) {
        let default = |definition: &EntityPropertyDescriptor| {
            PropertyValue { number: PropertyNumber::default_of(definition), dirty: true }
        };
        *self.properties.write() = (!definitions.is_empty()).then(|| {
            let values = definitions.iter().map(default).collect();
            Box::new(Properties { definitions, values })
        });
    }

    /// Validates and stores an entity property update. `None` restores the
    /// exact definition default, matching Java's `PropertyType.apply` reset.
    pub fn update_property(
        &self,
        identifier: &Identifier,
        value: Option<EntityPropertyValue>,
    ) -> Result<(), EntityDataManagerError> {
        self.update_properties(vec![(identifier.clone(), value)])
    }

    /// Does the same with several properties. All of them are validated first.
    pub fn update_properties(&self, updates: Vec<EntityPropertyUpdate>) -> Result<(), EntityDataManagerError> {
        let mut properties = self.properties.write();
        let properties = properties.as_deref_mut().ok_or(EntityDataManagerError::NoProperties)?;
        let mut new_values = Vec::with_capacity(updates.len());
        for (identifier, value) in updates {
            let Some(index) = properties.position(&identifier) else {
                return Err(EntityDataManagerError::UnknownProperty(identifier));
            };
            let definition = &properties.definitions[index];
            let value = value.unwrap_or_else(|| definition.default_value());
            let Some(number) = PropertyNumber::new(definition, &value) else {
                return Err(EntityDataManagerError::InvalidPropertyValue(identifier));
            };
            new_values.push((index, number));
        }
        for (index, number) in new_values {
            properties.values[index] = PropertyValue { number, dirty: true };
        }
        Ok(())
    }

    pub fn property_value(&self, identifier: &Identifier) -> Option<EntityPropertyValue> {
        let properties = self.properties.read();
        let properties = properties.as_deref()?;
        let index = properties.position(identifier)?;
        Some(properties.values[index].number.value(&properties.definitions[index]))
    }

    /// Drains values that have changed since the preceding Bedrock entity packet.
    /// Property indices are their declaration indices in the advertised schema,
    /// exactly as `GeyserEntityProperties.getPropertyIndex` supplies in Java.
    pub fn drain_dirty_properties(&self) -> (Vec<EntityIntProperty>, Vec<EntityFloatProperty>) {
        let mut ints = Vec::new();
        let mut floats = Vec::new();
        let mut properties = self.properties.write();
        let values = properties.as_deref_mut().map(|properties| properties.values.iter_mut());
        for (index, value) in (0..).zip(values.into_iter().flatten()) {
            if !std::mem::take(&mut value.dirty) {
                continue;
            }
            match value.number {
                PropertyNumber::Int(value) => ints.push(EntityIntProperty { index, value }),
                PropertyNumber::Float(value) => floats.push(EntityFloatProperty { index, value }),
                PropertyNumber::UnknownDefault => {}
            }
        }
        (ints, floats)
    }
}

/// The properties of one entity. What they are is the same for all with this definition.
struct Properties {
    definitions: Arc<[EntityPropertyDescriptor]>,
    /// In the order of the definitions
    values: Box<[PropertyValue]>,
}

#[derive(Clone, Copy)]
struct PropertyValue {
    number: PropertyNumber,
    /// Bedrock was not told yet
    dirty: bool,
}

/// A value as Bedrock gets it
#[derive(Clone, Copy)]
enum PropertyNumber {
    /// Also a boolean, and which one of the values of an enum it is
    Int(i32),
    Float(f32),
    /// The default of an enum that doesn't have it. Bedrock isn't told.
    UnknownDefault,
}

impl PropertyNumber {
    fn default_of(definition: &EntityPropertyDescriptor) -> Self {
        Self::new(definition, &definition.default_value()).unwrap_or(Self::UnknownDefault)
    }

    /// `None` if the property can't have this value
    fn new(definition: &EntityPropertyDescriptor, value: &EntityPropertyValue) -> Option<Self> {
        match (definition, value) {
            _ if !definition.accepts(value) => None,
            (_, EntityPropertyValue::Boolean(value)) => Some(Self::Int(i32::from(*value))),
            (_, EntityPropertyValue::Int(value)) => Some(Self::Int(*value)),
            (_, EntityPropertyValue::Float(value)) => Some(Self::Float(*value)),
            (EntityPropertyDescriptor::Enum { values, .. }, EntityPropertyValue::Enum(value)) => {
                values.iter().position(|candidate| candidate == value).map(|index| Self::Int(index as i32))
            }
            _ => None,
        }
    }

    fn value(self, definition: &EntityPropertyDescriptor) -> EntityPropertyValue {
        match (definition, self) {
            (EntityPropertyDescriptor::Boolean { .. }, Self::Int(value)) => EntityPropertyValue::Boolean(value != 0),
            (EntityPropertyDescriptor::Enum { values, .. }, Self::Int(index)) => {
                EntityPropertyValue::Enum(values[index as usize].clone())
            }
            (_, Self::Int(value)) => EntityPropertyValue::Int(value),
            (_, Self::Float(value)) => EntityPropertyValue::Float(value),
            (_, Self::UnknownDefault) => definition.default_value(),
        }
    }
}

impl Properties {
    fn position(&self, identifier: &Identifier) -> Option<usize> {
        self.definitions.iter().position(|definition| definition.identifier() == identifier)
    }
}

/// Only what is tracked can be read and overridden by extensions.
fn check_tracked(id: u32) -> Result<(), EntityDataManagerError> {
    if TRACKED.contains(&id) {
        Ok(())
    } else {
        Err(EntityDataManagerError::Untracked(id))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntityDataManagerError {
    Untracked(u32),
    /// The definition of the entity has none at all
    NoProperties,
    UnknownProperty(Identifier),
    InvalidPropertyValue(Identifier),
}

impl std::fmt::Display for EntityDataManagerError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Untracked(id) => {
                write!(formatter, "entity data ID {id} is not exposed to the API")
            }
            Self::NoProperties => formatter.write_str("the entity has no registered properties"),
            Self::UnknownProperty(identifier) => {
                write!(formatter, "entity property is not registered: {identifier}")
            }
            Self::InvalidPropertyValue(identifier) => write!(
                formatter,
                "entity property value is outside its registered domain: {identifier}"
            ),
        }
    }
}

impl std::error::Error for EntityDataManagerError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn override_restores_latest_server_value() {
        let manager = GeyserEntityDataManager::new();
        manager.put(3, EntityDataValue::Byte(2));
        manager
            .update_override(3, Some(EntityDataValue::Byte(7)))
            .unwrap();
        manager.put(3, EntityDataValue::Byte(4));
        assert_eq!(manager.value(3).unwrap(), Some(EntityDataValue::Byte(7)));
        manager.update_override(3, None).unwrap();
        assert_eq!(manager.value(3).unwrap(), Some(EntityDataValue::Byte(4)));
    }

    #[test]
    fn properties_keep_domains_and_reset_to_the_definition_default() {
        let manager = GeyserEntityDataManager::new();
        let property = EntityPropertyDescriptor::Int {
            identifier: Identifier::parse("test:age").unwrap(),
            default: 2,
            min: 0,
            max: 3,
        };
        manager.register_properties([property.clone()].into());
        manager
            .update_property(property.identifier(), Some(EntityPropertyValue::Int(3)))
            .unwrap();
        assert_eq!(
            manager.property_value(property.identifier()),
            Some(EntityPropertyValue::Int(3))
        );
        assert!(matches!(
            manager.update_property(property.identifier(), Some(EntityPropertyValue::Int(4))),
            Err(EntityDataManagerError::InvalidPropertyValue(_))
        ));
        manager
            .update_property(property.identifier(), None)
            .unwrap();
        assert_eq!(
            manager.property_value(property.identifier()),
            Some(EntityPropertyValue::Int(2))
        );
    }

    #[test]
    fn an_enum_is_sent_by_its_number_and_shared_by_all_entities() {
        let climate = |default: &str| EntityPropertyDescriptor::Enum {
            identifier: Identifier::parse("test:climate").unwrap(),
            default: default.to_string(),
            values: ["temperate", "warm", "cold"].map(str::to_string).into(),
        };
        let definitions: Arc<[_]> = [climate("warm")].into();
        let identifier = definitions[0].identifier();
        let value = |name: &str| Some(EntityPropertyValue::Enum(name.to_string()));
        let sent = |manager: &GeyserEntityDataManager| {
            manager.drain_dirty_properties().0.iter().map(|property| property.value).collect::<Vec<_>>()
        };

        let [cow, pig] = [(); 2].map(|_| GeyserEntityDataManager::new());
        cow.register_properties(definitions.clone());
        pig.register_properties(definitions.clone());
        assert_eq!((sent(&cow), sent(&pig)), (vec![1], vec![1]));
        cow.update_property(identifier, value("cold")).unwrap();
        assert_eq!((cow.property_value(identifier), pig.property_value(identifier)), (value("cold"), value("warm")));
        assert_eq!((sent(&cow), sent(&pig)), (vec![2], vec![]));
        assert!(cow.update_property(identifier, value("hot")).is_err());
        assert_eq!(cow.property_value(identifier), value("cold"));

        // Nobody checks the default of an extension. It can be read, but the client can't get it.
        let odd = GeyserEntityDataManager::new();
        odd.register_properties([climate("hot")].into());
        assert_eq!((odd.property_value(identifier), sent(&odd)), (value("hot"), vec![]));
        assert!(odd.update_property(identifier, None).is_err());
    }

    #[test]
    fn properties_keep_schema_order_and_encode_defaults_for_bedrock() {
        let manager = GeyserEntityDataManager::new();
        manager.register_properties([
            EntityPropertyDescriptor::Boolean {
                identifier: Identifier::parse("test:awake").unwrap(),
                default: true,
            },
            EntityPropertyDescriptor::Float {
                identifier: Identifier::parse("test:speed").unwrap(),
                default: 0.5,
                min: 0.0,
                max: 1.0,
            },
        ].into());
        let (ints, floats) = manager.drain_dirty_properties();
        assert_eq!(ints[0].index, 0);
        assert_eq!(ints[0].value, 1);
        assert_eq!(floats[0].index, 1);
        assert_eq!(floats[0].value, 0.5);
    }
}
