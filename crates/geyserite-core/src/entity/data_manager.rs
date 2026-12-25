//! Thread-safe entity metadata and override state.
//!
//! Ported from: org/geysermc/geyser/entity/GeyserEntityDataManager.java
//! Ported from: org/geysermc/geyser/entity/properties/GeyserEntityPropertyManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/8f6a9d20b/core/src/main/java/org/geysermc/geyser/entity/GeyserEntityDataManager.java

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
    data: RwLock<Data>,
    /// Most entities have none
    properties: RwLock<Option<Box<Properties>>>,
}

#[derive(Default)]
struct Data {
    /// The latest server-provided value of everything that was ever set.
    values: Entries,
    /// Only extensions set these
    overrides: Option<Box<Entries>>,
}

impl Data {
    fn overridden(&self, id: u32) -> Option<EntityDataValue> {
        self.overrides.as_ref()?.get(id)
    }
}

/// Sorted by the id. An entity has a dozen values, and there are a lot of entities.
#[derive(Default)]
struct Entries(Vec<Entry>);

struct Entry {
    id: u32,
    /// Bedrock was not told yet
    dirty: bool,
    value: StoredValue,
}

/// An [`EntityDataValue`] in half of the space
enum StoredValue {
    Byte(i8),
    Short(i16),
    Int(i32),
    Float(f32),
    Long(i64),
    Vector3i(i32, i32, i32),
    Vector3f(f32, f32, f32),
    /// Most entities have no name
    NoText,
    /// Text or NBT
    Large(Box<EntityDataValue>),
}

impl From<EntityDataValue> for StoredValue {
    fn from(value: EntityDataValue) -> Self {
        match value {
            EntityDataValue::Byte(value) => Self::Byte(value),
            EntityDataValue::Short(value) => Self::Short(value),
            EntityDataValue::Int(value) => Self::Int(value),
            EntityDataValue::Float(value) => Self::Float(value),
            EntityDataValue::Long(value) => Self::Long(value),
            EntityDataValue::Vector3i(x, y, z) => Self::Vector3i(x, y, z),
            EntityDataValue::Vector3f(x, y, z) => Self::Vector3f(x, y, z),
            EntityDataValue::String(text) if text.is_empty() => Self::NoText,
            value @ (EntityDataValue::String(_) | EntityDataValue::Nbt(_)) => Self::Large(Box::new(value)),
        }
    }
}

impl StoredValue {
    fn get(&self) -> EntityDataValue {
        match self {
            Self::Byte(value) => EntityDataValue::Byte(*value),
            Self::Short(value) => EntityDataValue::Short(*value),
            Self::Int(value) => EntityDataValue::Int(*value),
            Self::Float(value) => EntityDataValue::Float(*value),
            Self::Long(value) => EntityDataValue::Long(*value),
            Self::Vector3i(x, y, z) => EntityDataValue::Vector3i(*x, *y, *z),
            Self::Vector3f(x, y, z) => EntityDataValue::Vector3f(*x, *y, *z),
            Self::NoText => EntityDataValue::String(String::new()),
            Self::Large(value) => EntityDataValue::clone(value),
        }
    }
}

impl Entries {
    fn position(&self, id: u32) -> Result<usize, usize> {
        self.0.binary_search_by_key(&id, |entry| entry.id)
    }

    fn get(&self, id: u32) -> Option<EntityDataValue> {
        Some(self.0[self.position(id).ok()?].value.get())
    }

    /// Stores a value that Bedrock has to be told.
    fn put(&mut self, id: u32, value: EntityDataValue) {
        let entry = Entry { id, dirty: true, value: value.into() };
        match self.position(id) {
            Ok(index) => self.0[index] = entry,
            Err(index) => {
                // Only a few follow after the first ones, so doubling the space would waste it
                if self.0.len() == self.0.capacity() {
                    self.0.reserve_exact(4);
                }
                self.0.insert(index, entry);
            }
        }
    }

    fn remove(&mut self, id: u32) {
        if let Ok(index) = self.position(id) {
            self.0.remove(index);
        }
    }

    /// Has the value sent again, if there is one.
    fn mark_dirty(&mut self, id: u32) {
        if let Ok(index) = self.position(id) {
            self.0[index].dirty = true;
        }
    }

    fn set_all_dirty(&mut self, dirty: bool) {
        self.0.iter_mut().for_each(|entry| entry.dirty = dirty);
    }

    fn is_dirty(&self) -> bool {
        self.0.iter().any(|entry| entry.dirty)
    }

    /// Adds the values, or only those that Bedrock was not told yet.
    fn copy_to(&self, map: &mut EntityDataMap, only_dirty: bool) {
        let entries = self.0.iter().filter(|entry| entry.dirty || !only_dirty);
        map.entries.extend(entries.map(|entry| (entry.id, entry.value.get())));
    }
}

impl GeyserEntityDataManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores a server value and queues the API override, if active, as the
    /// effective Bedrock value. This is Java's `put` behavior.
    pub fn put(&self, id: u32, value: EntityDataValue) {
        self.data.write().values.put(id, value);
    }

    /// Forgets everything the server sent. The overrides of extensions stay.
    pub fn reset_values(&self) {
        let mut data = self.data.write();
        data.values = Entries::default();
        data.overrides.iter_mut().for_each(|overrides| overrides.set_all_dirty(true));
    }

    /// Updates an API override; `None` restores the most recently received
    /// server value. Only explicitly tracked metadata can be overridden.
    pub fn update_override(
        &self,
        id: u32,
        value: Option<EntityDataValue>,
    ) -> Result<(), EntityDataManagerError> {
        check_tracked(id)?;
        let mut data = self.data.write();
        match value {
            Some(value) => data.overrides.get_or_insert_with(Box::default).put(id, value),
            None => {
                data.overrides.iter_mut().for_each(|overrides| overrides.remove(id));
                data.values.mark_dirty(id);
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
        Ok(self.data.read().overridden(id))
    }

    /// The value without an override
    pub fn own_value(&self, id: u32) -> Option<EntityDataValue> {
        self.data.read().values.get(id)
    }

    /// Reads the current effective value for arbitrary entity-specific data.
    pub fn get(&self, id: u32) -> Option<EntityDataValue> {
        let data = self.data.read();
        data.overridden(id).or_else(|| data.values.get(id))
    }

    /// Adds every value, sent or not.
    pub fn apply_all(&self, map: &mut EntityDataMap) {
        let data = self.data.read();
        data.values.copy_to(map, false);
        data.overrides.iter().for_each(|overrides| overrides.copy_to(map, false));
    }

    /// Adds the values Bedrock was not told yet, and forgets that they were pending.
    pub fn apply(&self, map: &mut EntityDataMap) {
        // Most entities have nothing new when they are asked
        if !self.has_entries() {
            return;
        }
        let mut data = self.data.write();
        let Data { values, overrides } = &mut *data;
        values.copy_to(map, true);
        if let Some(overrides) = overrides {
            // An override is sent again if the server changes the value under it
            values.0.iter().filter(|entry| entry.dirty).for_each(|entry| overrides.mark_dirty(entry.id));
            overrides.copy_to(map, true);
            overrides.set_all_dirty(false);
        }
        values.set_all_dirty(false);
    }

    pub fn has_entries(&self) -> bool {
        let data = self.data.read();
        data.values.is_dirty() || data.overrides.as_ref().is_some_and(|overrides| overrides.is_dirty())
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
    fn values_are_sent_once_and_overrides_win() {
        use EntityDataValue::{Byte, Float, Int, Long, Nbt, Short, String as Text, Vector3f, Vector3i};
        let manager = GeyserEntityDataManager::new();
        let changes = || {
            let mut map = EntityDataMap::new();
            manager.apply(&mut map);
            map.entries.into_iter().collect::<Vec<_>>()
        };
        // In no order, one of every kind and an empty text
        let values = [
            (9, Text("name".into())), (3, Byte(1)), (7, Short(300)), (5, Long(-1)), (2, Int(8)), (6, Float(0.5)),
            (8, Vector3i(1, 2, 3)), (4, Vector3f(1.0, 2.0, 3.0)), (1, Nbt(vec![10, 0, 0])), (0, Text(String::new())),
        ];
        assert!(!manager.has_entries());
        values.iter().for_each(|(id, value)| manager.put(*id, value.clone()));
        let sorted: Vec<_> = std::collections::BTreeMap::from(values.clone()).into_iter().collect();
        assert!(manager.has_entries());
        assert_eq!(changes(), sorted);
        assert!(!manager.has_entries());
        assert_eq!(changes(), []);

        manager.update_override(3, Some(Byte(7))).unwrap();
        assert_eq!(changes(), [(3, Byte(7))]);
        manager.put(3, Byte(2));
        assert_eq!(changes(), [(3, Byte(7))]);
        assert_eq!((manager.get(3), manager.own_value(3)), (Some(Byte(7)), Some(Byte(2))));
        let mut all = EntityDataMap::new();
        manager.apply_all(&mut all);
        assert_eq!((all.entries.len(), all.get(3)), (10, Some(&Byte(7))));

        manager.reset_values();
        assert_eq!(changes(), [(3, Byte(7))]);
        manager.update_override(3, None).unwrap();
        assert_eq!((changes(), manager.get(3)), (vec![], None));
        assert_eq!(manager.update_override(9, None), Err(EntityDataManagerError::Untracked(9)));
        // The size matters, as every entity has a dozen of them
        assert_eq!(size_of::<Entry>(), 24);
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
