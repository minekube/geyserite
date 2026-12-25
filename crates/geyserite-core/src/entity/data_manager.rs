//! Thread-safe entity metadata and override state.
//!
//! Ported from: org/geysermc/geyser/entity/GeyserEntityDataManager.java
//! Ported from: org/geysermc/geyser/entity/properties/GeyserEntityPropertyManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/8f6a9d20b/core/src/main/java/org/geysermc/geyser/entity/GeyserEntityDataManager.java

use std::collections::{HashMap, HashSet};

use parking_lot::RwLock;

use bedrock_protocol_rs::packet::{EntityFloatProperty, EntityIntProperty};
use bedrock_protocol_rs::types::{EntityDataMap, EntityDataValue};
use geyserite_api::{EntityPropertyDescriptor, EntityPropertyUpdate, EntityPropertyValue, Identifier};

/// Separates server-provided metadata from API overrides while preserving the
/// latest effective value sent to Bedrock.
#[derive(Default)]
pub struct GeyserEntityDataManager {
    /// The latest server-provided value of everything that was ever set.
    values: RwLock<HashMap<u32, EntityDataValue>>,
    overrides: RwLock<HashMap<u32, EntityDataValue>>,
    /// What Bedrock was not told yet.
    dirty: RwLock<HashSet<u32>>,
    tracked: HashSet<u32>,
    properties: RwLock<HashMap<Identifier, EntityPropertyDescriptor>>,
    property_order: RwLock<Vec<Identifier>>,
    property_values: RwLock<HashMap<Identifier, EntityPropertyValue>>,
    dirty_properties: RwLock<HashSet<Identifier>>,
}

impl GeyserEntityDataManager {
    pub fn new(tracked: impl IntoIterator<Item = u32>) -> Self {
        Self {
            values: RwLock::new(HashMap::new()),
            overrides: RwLock::new(HashMap::new()),
            dirty: RwLock::new(HashSet::new()),
            tracked: tracked.into_iter().collect(),
            properties: RwLock::new(HashMap::new()),
            property_order: RwLock::new(Vec::new()),
            property_values: RwLock::new(HashMap::new()),
            dirty_properties: RwLock::new(HashSet::new()),
        }
    }

    /// Stores a server value and queues the API override, if active, as the
    /// effective Bedrock value. This is Java's `put` behavior.
    pub fn put(&self, id: u32, value: EntityDataValue) {
        self.values.write().insert(id, value);
        self.dirty.write().insert(id);
    }

    /// Lets a value be as if the server never sent it.
    pub fn forget(&self, id: u32) {
        self.values.write().remove(&id);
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
        if !self.tracked.contains(&id) {
            return Err(EntityDataManagerError::Untracked(id));
        }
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
        if !self.tracked.contains(&id) {
            return Err(EntityDataManagerError::Untracked(id));
        }
        Ok(self.get(id))
    }

    pub fn override_value(
        &self,
        id: u32,
    ) -> Result<Option<EntityDataValue>, EntityDataManagerError> {
        if !self.tracked.contains(&id) {
            return Err(EntityDataManagerError::Untracked(id));
        }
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
    pub fn register_properties(
        &self,
        properties: impl IntoIterator<Item = EntityPropertyDescriptor>,
    ) {
        let mut definitions = self.properties.write();
        // Everyone who holds several of them has to take them in this order
        let mut values = self.property_values.write();
        let mut order = self.property_order.write();
        let mut dirty = self.dirty_properties.write();
        for property in properties {
            let identifier = property.identifier().clone();
            if !definitions.contains_key(&identifier) {
                order.push(identifier.clone());
            }
            values.insert(identifier.clone(), property.default_value());
            definitions.insert(identifier.clone(), property);
            dirty.insert(identifier);
        }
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
        let definitions = self.properties.read();
        if definitions.is_empty() {
            return Err(EntityDataManagerError::NoProperties);
        }
        let mut new_values = Vec::with_capacity(updates.len());
        for (identifier, value) in updates {
            let Some(definition) = definitions.get(&identifier) else {
                return Err(EntityDataManagerError::UnknownProperty(identifier));
            };
            let value = value.unwrap_or_else(|| definition.default_value());
            if !definition.accepts(&value) {
                return Err(EntityDataManagerError::InvalidPropertyValue(identifier));
            }
            new_values.push((identifier, value));
        }
        drop(definitions);
        // The values first, or else the old ones could be sent for the last time in between
        let changed: Vec<_> = new_values.iter().map(|(identifier, _)| identifier.clone()).collect();
        self.property_values.write().extend(new_values);
        self.dirty_properties.write().extend(changed);
        Ok(())
    }

    pub fn property_value(&self, identifier: &Identifier) -> Option<EntityPropertyValue> {
        self.property_values.read().get(identifier).cloned()
    }

    /// Drains values that have changed since the preceding Bedrock entity packet.
    /// Property indices are their declaration indices in the advertised schema,
    /// exactly as `GeyserEntityProperties.getPropertyIndex` supplies in Java.
    pub fn drain_dirty_properties(&self) -> (Vec<EntityIntProperty>, Vec<EntityFloatProperty>) {
        let dirty: HashSet<_> = std::mem::take(&mut *self.dirty_properties.write());
        let definitions = self.properties.read();
        let values = self.property_values.read();
        let order = self.property_order.read();
        let mut ints = Vec::new();
        let mut floats = Vec::new();
        for (index, identifier) in order.iter().enumerate() {
            if !dirty.contains(identifier) {
                continue;
            }
            let (Some(definition), Some(value)) = (definitions.get(identifier), values.get(identifier)) else {
                continue;
            };
            match (definition, value) {
                (EntityPropertyDescriptor::Boolean { .. }, EntityPropertyValue::Boolean(value)) => {
                    ints.push(EntityIntProperty { index: index as u32, value: i32::from(*value) });
                }
                (EntityPropertyDescriptor::Int { .. }, EntityPropertyValue::Int(value)) => {
                    ints.push(EntityIntProperty { index: index as u32, value: *value });
                }
                (EntityPropertyDescriptor::Enum { values, .. }, EntityPropertyValue::Enum(value)) => {
                    if let Some(value) = values.iter().position(|candidate| candidate == value) {
                        ints.push(EntityIntProperty { index: index as u32, value: value as i32 });
                    }
                }
                (EntityPropertyDescriptor::Float { .. }, EntityPropertyValue::Float(value)) => {
                    floats.push(EntityFloatProperty { index: index as u32, value: *value });
                }
                _ => unreachable!("validated entity property value no longer matches its descriptor"),
            }
        }
        (ints, floats)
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
        let manager = GeyserEntityDataManager::new([3]);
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
        let manager = GeyserEntityDataManager::new([]);
        let property = EntityPropertyDescriptor::Int {
            identifier: Identifier::parse("test:age").unwrap(),
            default: 2,
            min: 0,
            max: 3,
        };
        manager.register_properties([property.clone()]);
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
    fn properties_keep_schema_order_and_encode_defaults_for_bedrock() {
        let manager = GeyserEntityDataManager::new([]);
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
        ]);
        let (ints, floats) = manager.drain_dirty_properties();
        assert_eq!(ints[0].index, 0);
        assert_eq!(ints[0].value, 1);
        assert_eq!(floats[0].index, 1);
        assert_eq!(floats[0].value, 0.5);
    }
}
