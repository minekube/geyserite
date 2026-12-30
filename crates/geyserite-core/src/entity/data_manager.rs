//! Thread-safe entity metadata and override state.
//!
//! Ported from: org/geysermc/geyser/entity/GeyserEntityDataManager.java
//! Ported from: org/geysermc/geyser/entity/properties/GeyserEntityPropertyManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/8f6a9d20b/core/src/main/java/org/geysermc/geyser/entity/GeyserEntityDataManager.java

use std::hash::{BuildHasher, Hash, Hasher, RandomState};
use std::mem::Discriminant;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, LazyLock};

use parking_lot::RwLock;

use bedrock_protocol_rs::packet::{EntityFloatProperty, EntityIntProperty};
use bedrock_protocol_rs::types::{EntityDataMap, EntityDataValue};
use geyserite_api::{EntityPropertyDescriptor, EntityPropertyUpdate, EntityPropertyValue, Identifier};

use super::data_behavior::TRACKED;
use crate::util::interner::{Interned, Interner};

/// Separates server-provided metadata from API overrides while preserving the
/// latest effective value sent to Bedrock.
///
/// Which data can be overridden is the same for all entities, see [`TRACKED`].
#[derive(Default)]
pub struct GeyserEntityDataManager {
    data: RwLock<Data>,
}

#[derive(Default)]
struct Data {
    /// The latest server-provided value of everything that was ever set.
    values: Values,
    rare: Option<Box<Rare>>,
}

/// What most entities have none of
#[derive(Default)]
struct Rare {
    /// Only extensions set these
    overrides: Option<Box<Entries>>,
    properties: Option<Properties>,
}

impl Data {
    fn overrides(&self) -> Option<&Entries> {
        self.rare.as_ref()?.overrides.as_deref()
    }

    fn overrides_mut(&mut self) -> Option<&mut Entries> {
        self.rare.as_mut()?.overrides.as_deref_mut()
    }

    fn overridden(&self, id: u32) -> Option<EntityDataValue> {
        self.overrides()?.get(id)
    }

    fn properties(&self) -> Option<&Properties> {
        self.rare.as_ref()?.properties.as_ref()
    }

    fn properties_mut(&mut self) -> Option<&mut Properties> {
        self.rare.as_mut()?.properties.as_mut()
    }
}

enum Values {
    /// Bedrock may not know all of them yet, or no other entity has the same
    Own(Entries),
    /// The same as those of other entities, such as a mob that several players see. Every player was told
    /// all of them already.
    Shared(Interned<Entries>),
}

static VALUES: LazyLock<Interner<Entries>> = LazyLock::new(Interner::default);
static HASHER: LazyLock<RandomState> = LazyLock::new(RandomState::new);
/// A part of the hash of values that some entity had, in a place that the rest of the hash tells. Newer ones
/// replace older ones.
static SEEN: [AtomicU32; 4096] = [const { AtomicU32::new(0) }; 4096];

fn seen_before(hash: u64) -> bool {
    let mark = (hash >> 32) as u32;
    SEEN[hash as usize % SEEN.len()].swap(mark, Ordering::Relaxed) == mark
}

impl Default for Values {
    fn default() -> Self {
        Self::Own(Entries::default())
    }
}

impl Values {
    fn read(&self) -> &Entries {
        match self {
            Self::Own(values) => values,
            Self::Shared(values) => values,
        }
    }

    /// To change them, only for this entity
    fn change(&mut self) -> &mut Entries {
        if let Self::Shared(values) = self {
            *self = Self::Own(Entries::clone(values));
        }
        match self {
            Self::Own(values) => values,
            Self::Shared(_) => unreachable!("they are its own now"),
        }
    }

    /// Bedrock was told all of them. Sharing takes more space than one list, so it needs a second entity.
    fn sent(&mut self) {
        let Self::Own(values) = self else { return };
        if !values.is_dirty() {
            return;
        }
        values.set_all_dirty(false);
        let hash = HASHER.hash_one(&*values);
        let shared = if seen_before(hash) {
            let mut values = std::mem::take(values);
            values.small.shrink_to_fit();
            Some(VALUES.share(&hash, values, Entries::eq))
        } else {
            VALUES.find(&hash, |known| known == values)
        };
        if let Some(shared) = shared {
            *self = Self::Shared(shared);
        }
    }
}

/// Every id is in one of the lists, which are sorted by the id. An entity has a dozen values, and there are
/// a lot of entities.
#[derive(Default, Clone, PartialEq, Eq, Hash)]
struct Entries {
    small: Vec<Entry>,
    /// Vectors, texts and NBT with something in it. Most entities have none, so an empty list has to be as small as possible.
    #[expect(clippy::box_collection, reason = "nothing takes 8 bytes instead of 24")]
    large: Option<Box<Vec<LargeEntry>>>,
}

/// A value in eight bytes
#[derive(Clone, PartialEq, Eq)]
struct Entry {
    /// The bits of the number
    value: u32,
    id: u16,
    kind: Kind,
    /// Bedrock was not told yet
    dirty: bool,
}

impl Hash for Entry {
    /// At once, as this is five times as fast as one field after the other
    fn hash<H: Hasher>(&self, state: &mut H) {
        let [id, kind, dirty] = [u64::from(self.id), self.kind as u64, u64::from(self.dirty)];
        state.write_u64(u64::from(self.value) << 32 | id << 16 | kind << 8 | dirty);
    }
}

#[derive(Clone)]
struct LargeEntry {
    id: u16,
    dirty: bool,
    value: EntityDataValue,
}

impl LargeEntry {
    /// All that there is to compare, with floats by their bits
    fn content(&self) -> (u16, bool, Discriminant<EntityDataValue>, [u32; 3], &[u8]) {
        let (numbers, bytes): (_, &[u8]) = match &self.value {
            EntityDataValue::String(text) => ([0; 3], text.as_bytes()),
            EntityDataValue::Nbt(bytes) => ([0; 3], bytes),
            EntityDataValue::Vector3i(x, y, z) => ([x, y, z].map(|value| *value as u32), &[]),
            EntityDataValue::Vector3f(x, y, z) => ([x, y, z].map(|value| value.to_bits()), &[]),
            EntityDataValue::Long(value) => ([(*value >> 32) as u32, *value as u32, 0], &[]),
            small => ([to_bits(small).map_or(0, |(_, bits)| bits), 0, 0], &[]),
        };
        (self.id, self.dirty, std::mem::discriminant(&self.value), numbers, bytes)
    }
}

impl PartialEq for LargeEntry {
    fn eq(&self, other: &Self) -> bool {
        self.content() == other.content()
    }
}

impl Eq for LargeEntry {}

impl Hash for LargeEntry {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.content().hash(state);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Byte,
    Short,
    Int,
    Float,
    /// As long as it isn't larger than an int, like the id of an entity
    Long,
    EmptyText,
    /// The hitbox of who can't be touched
    EmptyCompound,
}

/// In network format, without a name
const EMPTY_COMPOUND: [u8; 3] = [10, 0, 0];

/// `None` for a value that is large
fn to_bits(value: &EntityDataValue) -> Option<(Kind, u32)> {
    Some(match value {
        EntityDataValue::Byte(value) => (Kind::Byte, i32::from(*value) as u32),
        EntityDataValue::Short(value) => (Kind::Short, i32::from(*value) as u32),
        EntityDataValue::Int(value) => (Kind::Int, *value as u32),
        EntityDataValue::Float(value) => (Kind::Float, value.to_bits()),
        EntityDataValue::Long(value) => (Kind::Long, i32::try_from(*value).ok()? as u32),
        EntityDataValue::String(text) if text.is_empty() => (Kind::EmptyText, 0),
        EntityDataValue::Nbt(bytes) if *bytes == EMPTY_COMPOUND => (Kind::EmptyCompound, 0),
        _ => return None,
    })
}

impl Entry {
    fn value(&self) -> EntityDataValue {
        match self.kind {
            Kind::Byte => EntityDataValue::Byte(self.value as i8),
            Kind::Short => EntityDataValue::Short(self.value as i16),
            Kind::Int => EntityDataValue::Int(self.value as i32),
            Kind::Float => EntityDataValue::Float(f32::from_bits(self.value)),
            Kind::Long => EntityDataValue::Long(i64::from(self.value as i32)),
            Kind::EmptyText => EntityDataValue::String(String::new()),
            Kind::EmptyCompound => EntityDataValue::Nbt(EMPTY_COMPOUND.into()),
        }
    }
}

/// Replaces the entry with this id or adds it. The list only grows a bit at a time, as doubling it would
/// waste the space in every entity.
fn put_sorted<T>(list: &mut Vec<T>, id: u16, id_of: impl Fn(&T) -> u16, entry: T, growth: usize) {
    match list.binary_search_by_key(&id, id_of) {
        Ok(index) => list[index] = entry,
        Err(index) => {
            if list.len() == list.capacity() {
                list.reserve_exact(growth);
            }
            list.insert(index, entry);
        }
    }
}

impl Entries {
    fn large(&self) -> impl Iterator<Item = &LargeEntry> {
        self.large.iter().flat_map(|list| list.iter())
    }

    fn get(&self, id: u32) -> Option<EntityDataValue> {
        let small = self.small.iter().find(|entry| u32::from(entry.id) == id).map(Entry::value);
        small.or_else(|| self.large().find(|entry| u32::from(entry.id) == id).map(|entry| entry.value.clone()))
    }

    /// Stores a value that Bedrock has to be told.
    fn put(&mut self, id: u32, value: EntityDataValue) {
        let short_id = u16::try_from(id).expect("Bedrock has far less kinds of entity data");
        if let Some((kind, value)) = to_bits(&value) {
            if let Some(large) = &mut self.large {
                large.retain(|entry| entry.id != short_id);
            }
            let entry = Entry { value, id: short_id, kind, dirty: true };
            put_sorted(&mut self.small, short_id, |entry| entry.id, entry, 4);
        } else {
            self.small.retain(|entry| entry.id != short_id);
            let entry = LargeEntry { id: short_id, dirty: true, value };
            put_sorted(self.large.get_or_insert_with(Box::default), short_id, |entry| entry.id, entry, 1);
        }
    }

    fn remove(&mut self, id: u32) {
        self.small.retain(|entry| u32::from(entry.id) != id);
        if let Some(large) = &mut self.large {
            large.retain(|entry| u32::from(entry.id) != id);
        }
    }

    /// Whether Bedrock was not told yet, by the id
    fn dirty(&mut self) -> impl Iterator<Item = (u32, &mut bool)> {
        let small = self.small.iter_mut().map(|entry| (entry.id.into(), &mut entry.dirty));
        let large = self.large.iter_mut().flat_map(|list| list.iter_mut());
        small.chain(large.map(|entry| (entry.id.into(), &mut entry.dirty)))
    }

    fn dirty_ids(&self) -> impl Iterator<Item = u32> + '_ {
        let small = self.small.iter().filter(|entry| entry.dirty).map(|entry| entry.id);
        small.chain(self.large().filter(|entry| entry.dirty).map(|entry| entry.id)).map(u32::from)
    }

    /// Has the value sent again, if there is one.
    fn mark_dirty(&mut self, id: u32) {
        self.dirty().filter(|(other, _)| *other == id).for_each(|(_, dirty)| *dirty = true);
    }

    fn set_all_dirty(&mut self, is_dirty: bool) {
        self.dirty().for_each(|(_, dirty)| *dirty = is_dirty);
    }

    fn is_dirty(&self) -> bool {
        self.dirty_ids().next().is_some()
    }

    /// Adds the values, or only those that Bedrock was not told yet.
    fn copy_to(&self, map: &mut EntityDataMap, only_dirty: bool) {
        let small = self.small.iter().filter(|entry| entry.dirty || !only_dirty);
        map.entries.extend(small.map(|entry| (entry.id.into(), entry.value())));
        let large = self.large().filter(|entry| entry.dirty || !only_dirty);
        map.entries.extend(large.map(|entry| (entry.id.into(), entry.value.clone())));
    }
}

impl GeyserEntityDataManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores a server value and queues the API override, if active, as the
    /// effective Bedrock value. This is Java's `put` behavior.
    pub fn put(&self, id: u32, value: EntityDataValue) {
        self.data.write().values.change().put(id, value);
    }

    /// Lets a value be as if the server never sent it.
    pub fn forget(&self, id: u32) {
        let mut data = self.data.write();
        if data.values.read().get(id).is_some() {
            data.values.change().remove(id);
        }
    }

    /// Forgets everything the server sent. The overrides of extensions stay.
    pub fn reset_values(&self) {
        let mut data = self.data.write();
        data.values = Values::default();
        data.overrides_mut().into_iter().for_each(|overrides| overrides.set_all_dirty(true));
    }

    /// Updates an API override; `None` restores the most recently received
    /// server value. Only explicitly tracked metadata can be overridden.
    pub fn update_override(&self, id: u32, value: Option<EntityDataValue>) -> Result<(), EntityDataManagerError> {
        check_tracked(id)?;
        let mut data = self.data.write();
        match value {
            Some(value) => {
                let rare = data.rare.get_or_insert_with(Box::default);
                rare.overrides.get_or_insert_with(Box::default).put(id, value);
            }
            None => {
                data.overrides_mut().into_iter().for_each(|overrides| overrides.remove(id));
                if data.values.read().get(id).is_some() {
                    data.values.change().mark_dirty(id);
                }
            }
        }
        Ok(())
    }

    pub fn value(&self, id: u32) -> Result<Option<EntityDataValue>, EntityDataManagerError> {
        check_tracked(id)?;
        Ok(self.get(id))
    }

    pub fn override_value(&self, id: u32) -> Result<Option<EntityDataValue>, EntityDataManagerError> {
        check_tracked(id)?;
        Ok(self.data.read().overridden(id))
    }

    /// The value without an override
    pub fn own_value(&self, id: u32) -> Option<EntityDataValue> {
        self.data.read().values.read().get(id)
    }

    /// Reads the current effective value for arbitrary entity-specific data.
    pub fn get(&self, id: u32) -> Option<EntityDataValue> {
        let data = self.data.read();
        data.overridden(id).or_else(|| data.values.read().get(id))
    }

    /// Adds every value, sent or not.
    pub fn apply_all(&self, map: &mut EntityDataMap) {
        let data = self.data.read();
        data.values.read().copy_to(map, false);
        data.overrides().into_iter().for_each(|overrides| overrides.copy_to(map, false));
    }

    /// Adds the values Bedrock was not told yet, and forgets that they were pending.
    pub fn apply(&self, map: &mut EntityDataMap) {
        // Most entities have nothing new when they are asked
        if !self.has_entries() {
            return;
        }
        let mut data = self.data.write();
        let Data { values, rare } = &mut *data;
        values.read().copy_to(map, true);
        if let Some(overrides) = rare.as_mut().and_then(|rare| rare.overrides.as_mut()) {
            // An override is sent again if the server changes the value under it
            values.read().dirty_ids().for_each(|id| overrides.mark_dirty(id));
            overrides.copy_to(map, true);
            overrides.set_all_dirty(false);
        }
        values.sent();
    }

    /// Forgets which values are pending, for when all of them are sent.
    pub fn mark_sent(&self) {
        let mut data = self.data.write();
        data.values.sent();
        data.overrides_mut().into_iter().for_each(|overrides| overrides.set_all_dirty(false));
    }

    pub fn has_entries(&self) -> bool {
        let data = self.data.read();
        data.values.read().is_dirty() || data.overrides().is_some_and(Entries::is_dirty)
    }

    /// Registers the complete property descriptors declared by an entity
    /// definition and seeds each current value with its Java-defined default.
    pub fn register_properties(&self, definitions: Arc<[EntityPropertyDescriptor]>) {
        let default = |definition: &EntityPropertyDescriptor| PropertyValue {
            number: PropertyNumber::default_of(definition),
            dirty: true,
        };
        let mut data = self.data.write();
        if !definitions.is_empty() || data.rare.is_some() {
            data.rare.get_or_insert_with(Box::default).properties = (!definitions.is_empty()).then(|| {
                let values = definitions.iter().map(default).collect();
                Properties { definitions, values }
            });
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
        let mut data = self.data.write();
        let properties = data.properties_mut().ok_or(EntityDataManagerError::NoProperties)?;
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
        let data = self.data.read();
        let properties = data.properties()?;
        let index = properties.position(identifier)?;
        Some(properties.values[index].number.value(&properties.definitions[index]))
    }

    /// Tells these values once more with the next packet, if the entity has them.
    pub fn repeat(&self, ids: &[u32]) {
        let mut data = self.data.write();
        for id in ids {
            if data.values.read().get(*id).is_some() {
                data.values.change().mark_dirty(*id);
            }
        }
    }

    /// Tells all properties once more with the next packet.
    pub fn repeat_properties(&self) {
        let mut data = self.data.write();
        for value in data.properties_mut().into_iter().flat_map(|properties| properties.values.iter_mut()) {
            value.dirty = true;
        }
    }

    /// Drains values that have changed since the preceding Bedrock entity packet.
    /// Property indices are their declaration indices in the advertised schema,
    /// exactly as `GeyserEntityProperties.getPropertyIndex` supplies in Java.
    pub fn drain_dirty_properties(&self) -> (Vec<EntityIntProperty>, Vec<EntityFloatProperty>) {
        let mut ints = Vec::new();
        let mut floats = Vec::new();
        let mut data = self.data.write();
        let values = data.properties_mut().map(|properties| properties.values.iter_mut());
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
            Self::InvalidPropertyValue(identifier) => {
                write!(formatter, "entity property value is outside its registered domain: {identifier}")
            }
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
        manager.update_override(3, Some(EntityDataValue::Byte(7))).unwrap();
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
        manager.update_property(property.identifier(), Some(EntityPropertyValue::Int(3))).unwrap();
        assert_eq!(manager.property_value(property.identifier()), Some(EntityPropertyValue::Int(3)));
        assert!(matches!(
            manager.update_property(property.identifier(), Some(EntityPropertyValue::Int(4))),
            Err(EntityDataManagerError::InvalidPropertyValue(_))
        ));
        manager.update_property(property.identifier(), None).unwrap();
        assert_eq!(manager.property_value(property.identifier()), Some(EntityPropertyValue::Int(2)));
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
            (9, Text("name".into())),
            (3, Byte(1)),
            (7, Short(300)),
            (5, Long(-1)),
            (2, Int(8)),
            (6, Float(0.5)),
            (8, Vector3i(1, 2, 3)),
            (4, Vector3f(1.0, 2.0, 3.0)),
            (1, Nbt(vec![10, 0, 0])),
            (10, Nbt(vec![10, 0, 1, 7, 0])),
            (0, Text(String::new())),
        ];
        assert!(!manager.has_entries());
        values.iter().for_each(|(id, value)| manager.put(*id, value.clone()));
        let sorted: Vec<_> = std::collections::BTreeMap::from(values).into_iter().collect();
        assert!(manager.has_entries());
        assert_eq!(changes(), sorted);
        assert!(!manager.has_entries());
        assert_eq!(changes(), []);

        // A value can become a large one and a small one again
        for value in
            [Long(i64::MAX), Long(i32::MIN.into()), Text("new".into()), Float(-0.5), Short(-7), Byte(-7), Int(-7)]
        {
            manager.put(5, value.clone());
            assert_eq!(changes(), [(5, value.clone())]);
            assert_eq!(manager.get(5), Some(value));
        }

        manager.update_override(3, Some(Byte(7))).unwrap();
        assert_eq!(changes(), [(3, Byte(7))]);
        manager.put(3, Byte(2));
        assert_eq!(changes(), [(3, Byte(7))]);
        assert_eq!((manager.get(3), manager.own_value(3)), (Some(Byte(7)), Some(Byte(2))));
        let mut all = EntityDataMap::new();
        manager.apply_all(&mut all);
        assert_eq!((all.entries.len(), all.get(3)), (11, Some(&Byte(7))));
        manager.put(3, Byte(2));
        manager.mark_sent();
        assert!(!manager.has_entries());

        manager.reset_values();
        assert_eq!(changes(), [(3, Byte(7))]);
        manager.update_override(3, None).unwrap();
        assert_eq!((changes(), manager.get(3)), (vec![], None));
        assert_eq!(manager.update_override(9, None), Err(EntityDataManagerError::Untracked(9)));
        // The size matters, as every entity has a dozen of them
        assert_eq!(size_of::<Entry>(), 8);
    }

    /// A mob as many players see it, with a value that can be different
    fn zombie(value: i32) -> GeyserEntityDataManager {
        let manager = GeyserEntityDataManager::new();
        (0..11).for_each(|id| manager.put(201 + id, EntityDataValue::Int(7)));
        manager.put(200, EntityDataValue::Int(value));
        manager.put(4, EntityDataValue::String("A zombie with a name of its own".into()));
        manager.put(56, EntityDataValue::Vector3f(0.0, 1.5, -0.0));
        manager.mark_sent();
        manager
    }

    fn shared(manager: &GeyserEntityDataManager) -> Option<Interned<Entries>> {
        match &manager.data.read().values {
            Values::Own(_) => None,
            Values::Shared(values) => Some(values.clone()),
        }
    }

    #[test]
    fn equal_values_are_there_once_and_others_need_no_more_than_the_list() {
        use crate::test_allocator::{kept, usually_kept};
        let all = RwLock::new(Vec::with_capacity(1000));
        let bytes = usually_kept(|| all.write().extend((0..1000).map(|_| zombie(-1))), || all.write().clear());
        assert!(bytes < 1000, "{bytes} bytes for the values of 1000 equal entities");

        let list = 12 * size_of::<Entry>() + size_of::<Vec<LargeEntry>>() + 2 * size_of::<LargeEntry>() + 31;
        // Other tests have some of the values below 1000
        let bytes = kept(|| all.write().extend((1000..2000).map(zombie)));
        assert_eq!(bytes, 1000 * list, "for the values of 1000 different entities");
        assert!(all.read().iter().all(|manager| shared(manager).is_none()));
        // The size matters, as every entity has one
        assert!(size_of::<GeyserEntityDataManager>() <= 48);
    }

    #[test]
    fn a_change_of_shared_values_is_for_one_entity() {
        use EntityDataValue::{Float, Int, String as Text, Vector3f};
        let is_same = |one: &GeyserEntityDataManager, other: &GeyserEntityDataManager| {
            Interned::ptr_eq(&shared(one).unwrap(), &shared(other).unwrap())
        };
        assert!(shared(&zombie(-2)).is_none(), "there was no other one yet");
        // Another test can take the place in `SEEN`, but that doesn't happen again and again
        let first = (0..100).map(|_| zombie(-2)).find(|zombie| shared(zombie).is_some()).expect("they are equal");
        let other = zombie(-2);
        assert!(is_same(&first, &other));
        other.put(200, Int(8));
        assert_eq!((first.get(200), other.get(200)), (Some(Int(-2)), Some(Int(8))));
        assert!(!first.has_entries());
        assert!(other.has_entries() && shared(&other).is_none());
        other.put(200, Int(-2));
        other.mark_sent();
        assert!(is_same(&first, &other), "it is as it was");

        // What looks almost the same isn't
        for (id, value) in
            [(56, Vector3f(0.0, 1.5, 0.0)), (201, Float(f32::from_bits(7))), (4, Text("A zombie".into()))]
        {
            let changed = [(); 2].map(|()| {
                let zombie = zombie(-2);
                zombie.put(id, value.clone());
                zombie.mark_sent();
                zombie
            });
            let values = shared(&changed[1]);
            assert!(!values.is_some_and(|values| Interned::ptr_eq(&values, &shared(&first).unwrap())), "{value:?}");
            changed[1].forget(id);
            assert_eq!((changed[1].get(id), changed[1].has_entries()), (None, false));
        }
        assert_eq!(first.get(4), Some(Text("A zombie with a name of its own".into())));
    }

    /// In Java every player has an entity of their own with its `dirtyMetadata`
    #[test]
    fn every_player_is_told_what_changes_even_if_the_values_are_shared() {
        use EntityDataValue::{Byte, Int};
        let changes = |manager: &GeyserEntityDataManager| {
            let mut map = EntityDataMap::new();
            manager.apply(&mut map);
            map.entries.into_iter().collect::<Vec<_>>()
        };
        let players = [(); 5].map(|()| zombie(-3));
        // The first ones share the new values already when the server tells the others
        for value in [1, 2, 1] {
            for player in &players {
                player.put(200, Int(value));
                assert_eq!(changes(player), [(200, Int(value))]);
                assert_eq!(changes(player), []);
            }
        }
        assert!(players.iter().any(|player| shared(player).is_some()));

        // All are told by the server before the first one is sent. Setting the same value sends it again, too.
        players.iter().for_each(|player| player.put(200, Int(1)));
        players.iter().for_each(|player| assert_eq!(changes(player), [(200, Int(1))]));

        // An extension changes it for one player only
        players[4].update_override(3, Some(Byte(7))).unwrap();
        players.iter().for_each(|player| player.put(3, Byte(2)));
        let told = players.each_ref().map(changes);
        assert_eq!(told, [2, 2, 2, 2, 7].map(|value| vec![(3, Byte(value))]));
        players[4].update_override(3, None).unwrap();
        assert_eq!(players.each_ref().map(changes), [vec![], vec![], vec![], vec![], vec![(3, Byte(2))]]);
        // Who comes later gets all of it
        let mut all = EntityDataMap::new();
        players[2].apply_all(&mut all);
        assert_eq!(all.entries.len(), 15);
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

        let [cow, pig] = [(); 2].map(|()| GeyserEntityDataManager::new());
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
        manager.register_properties(
            [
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
            ]
            .into(),
        );
        let (ints, floats) = manager.drain_dirty_properties();
        assert_eq!(ints[0].index, 0);
        assert_eq!(ints[0].value, 1);
        assert_eq!(floats[0].index, 1);
        assert_eq!(floats[0].value, 0.5);
    }
}
