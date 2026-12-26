//! Bedrock entity-definition registry used by standalone entity spawning.
//!
//! Ported from:
//! - org/geysermc/geyser/entity/BedrockEntityDefinition.java
//! - org/geysermc/geyser/entity/CustomBedrockEntityDefinition.java
//! - org/geysermc/geyser/entity/BedrockEntityDefinitions.java
//! - org/geysermc/geyser/entity/properties/GeyserEntityProperties.java
//! - org/geysermc/geyser/entity/properties/type/AbstractEnumProperty.java
//! - org/geysermc/geyser/entity/properties/type/BooleanProperty.java
//! - org/geysermc/geyser/entity/properties/type/EnumProperty.java
//! - org/geysermc/geyser/entity/properties/type/FloatProperty.java
//! - org/geysermc/geyser/entity/properties/type/IntProperty.java
//! - org/geysermc/geyser/entity/properties/type/PropertyType.java
//! - org/geysermc/geyser/entity/properties/type/StringEnumProperty.java
//! Link: https://github.com/GeyserMC/Geyser/tree/8f6a9d20b/core/src/main/java/org/geysermc/geyser/entity

use std::{
    borrow::Cow,
    collections::HashMap,
    sync::{atomic::{AtomicI32, Ordering}, Arc},
};

use bedrock_protocol_rs::packet::{AvailableEntityIdentifiersPacket, SyncEntityPropertyPacket};
use bytes::Bytes;
use parking_lot::RwLock;

use geyserite_api::{
    CustomEntityDefinition, CustomEntityDefinitionError, EntityDefinitionProvider,
    EntityDefinitionRegistrar, EntityPropertyDescriptor, GeyserEntityDefinition, Identifier,
};

use crate::resources;
use crate::translator::item::item_translator::write_packet;
use crate::util::written_packets::WrittenPackets;

/// The entities of the game, as network NBT
fn vanilla_identifiers() -> Cow<'static, [u8]> {
    resources::read("bedrock/entity_identifiers.dat").expect("the entity identifiers are part of the program")
}

/// The properties of the entities of the game: how many have some, then for each of them the size and the
/// network NBT. The numbers are little endian `u16`.
fn vanilla_property_data() -> Cow<'static, [u8]> {
    resources::read("bedrock/entity_properties.dat").expect("the entity properties are part of the program")
}

/// A built-in Bedrock entity definition and its registered property identities.
#[derive(Debug)]
pub struct BedrockEntityDefinition {
    identifier: Identifier,
    properties: RwLock<Arc<[EntityPropertyDescriptor]>>,
    registered: bool,
}

impl BedrockEntityDefinition {
    pub fn new(identifier: Identifier, properties: Vec<EntityPropertyDescriptor>) -> Self {
        Self {
            identifier,
            properties: RwLock::new(properties.into()),
            registered: true,
        }
    }

    fn unregistered(identifier: Identifier) -> Self {
        Self {
            identifier,
            properties: RwLock::new(Arc::new([])),
            registered: false,
        }
    }

    fn add_property(&self, property: EntityPropertyDescriptor) {
        let mut properties = self.properties.write();
        *properties = properties.iter().cloned().chain([property]).collect();
    }
}

impl GeyserEntityDefinition for BedrockEntityDefinition {
    fn identifier(&self) -> &Identifier {
        &self.identifier
    }
    fn properties(&self) -> Arc<[EntityPropertyDescriptor]> {
        self.properties.read().clone()
    }
    fn vanilla(&self) -> bool {
        self.identifier.is_vanilla()
    }
    fn registered(&self) -> bool {
        self.registered
    }
}

/// Thread-safe registry frozen after the definition lifecycle event finishes.
///
/// Lookups occur during packet translation while extension registration happens
/// during startup, so registration refuses additions after `freeze` rather than
/// silently accepting entity types which were never announced to Bedrock.
#[derive(Default)]
pub struct BedrockEntityDefinitionRegistry {
    definitions: RwLock<HashMap<Identifier, Arc<dyn GeyserEntityDefinition>>>,
    vanilla_definitions: RwLock<HashMap<Identifier, Arc<BedrockEntityDefinition>>>,
    custom_definitions: RwLock<HashMap<Identifier, Arc<CustomEntityDefinition>>>,
    custom_runtime_ids: RwLock<HashMap<Identifier, i32>>,
    unregistered_custom: RwLock<HashMap<Identifier, Arc<CustomEntityDefinition>>>,
    frozen: RwLock<bool>,
    next_custom_runtime_id: AtomicI32,
    property_packets: WrittenPackets,
    identifier_packet: WrittenPackets,
}

impl BedrockEntityDefinitionRegistry {
    pub fn new() -> Self {
        Self {
            next_custom_runtime_id: AtomicI32::new(100_000),
            ..Self::default()
        }
    }

    pub fn register_vanilla(
        &self,
        definition: BedrockEntityDefinition,
    ) -> Result<(), DefinitionRegistrationError> {
        if !definition.vanilla() {
            return Err(DefinitionRegistrationError::ExpectedVanilla(
                definition.identifier().clone(),
            ));
        }
        if *self.frozen.read() {
            return Err(DefinitionRegistrationError::Frozen);
        }
        let identifier = definition.identifier().clone();
        let definition = Arc::new(definition);
        let mut definitions = self.definitions.write();
        if definitions.contains_key(&identifier) {
            return Err(DefinitionRegistrationError::Duplicate(identifier));
        }
        definitions.insert(identifier.clone(), definition.clone());
        self.vanilla_definitions.write().insert(identifier, definition);
        Ok(())
    }

    pub fn register_custom(
        &self,
        definition: Arc<CustomEntityDefinition>,
    ) -> Result<Arc<CustomEntityDefinition>, DefinitionRegistrationError> {
        if definition.vanilla() {
            return Err(DefinitionRegistrationError::ExpectedCustom(
                definition.identifier().clone(),
            ));
        }
        if *self.frozen.read() {
            return Err(DefinitionRegistrationError::Frozen);
        }
        let identifier = definition.identifier().clone();
        let mut definitions = self.definitions.write();
        if definitions.contains_key(&identifier) {
            return Err(DefinitionRegistrationError::Duplicate(identifier));
        }
        definition.mark_registered();
        definitions.insert(identifier, definition.clone());
        self.custom_definitions
            .write()
            .insert(definition.identifier().clone(), definition.clone());
        Ok(definition)
    }

    pub fn get(&self, identifier: &Identifier) -> Option<Arc<dyn GeyserEntityDefinition>> {
        self.definitions.read().get(identifier).cloned()
    }

    pub fn definitions(&self) -> Vec<Arc<dyn GeyserEntityDefinition>> {
        self.definitions.read().values().cloned().collect()
    }

    pub fn custom_definitions(&self) -> Vec<Arc<dyn GeyserEntityDefinition>> {
        self.definitions
            .read()
            .values()
            .filter(|definition| !definition.vanilla())
            .cloned()
            .collect()
    }

    pub fn freeze(&self) {
        *self.frozen.write() = true;
        for definition in self.custom_definitions.read().values() {
            definition.freeze_properties();
        }
    }
    pub fn is_frozen(&self) -> bool {
        *self.frozen.read()
    }

    fn register_property(
        &self,
        entity_identifier: &Identifier,
        property: EntityPropertyDescriptor,
    ) -> Result<EntityPropertyDescriptor, DefinitionRegistrationError> {
        if *self.frozen.read() {
            return Err(DefinitionRegistrationError::Frozen);
        }
        if property.identifier().is_vanilla() {
            return Err(DefinitionRegistrationError::VanillaProperty(
                property.identifier().clone(),
            ));
        }
        validate_property(&property)?;
        let existing = self
            .get(entity_identifier)
            .ok_or_else(|| DefinitionRegistrationError::UnknownDefinition(entity_identifier.clone()))?;
        let existing_properties = existing.properties();
        // Java compares one too late and lets a 33rd property in
        if existing_properties.len() >= 32 {
            return Err(DefinitionRegistrationError::TooManyProperties(
                entity_identifier.clone(),
            ));
        }
        if existing_properties
            .iter()
            .any(|existing| existing.identifier() == property.identifier())
        {
            return Err(DefinitionRegistrationError::DuplicateProperty(
                property.identifier().clone(),
            ));
        }
        if let Some(definition) = self.custom_definitions.read().get(entity_identifier) {
            definition
                .add_property(property.clone())
                .expect("registry and definition property lifecycles are synchronized");
            return Ok(property);
        }
        if let Some(definition) = self.vanilla_definitions.read().get(entity_identifier) {
            definition.add_property(property.clone());
            return Ok(property);
        }
        Err(DefinitionRegistrationError::UnknownDefinition(entity_identifier.clone()))
    }

    /// Tells a client the properties that entities can have, first of those of the game
    ///
    /// Ported from: `GeyserSession.syncEntityProperties`
    pub fn property_packets(&self, codec: i32) -> Arc<[Bytes]> {
        self.written(&self.property_packets, codec, || {
            let custom = self.entity_property_data().unwrap_or_else(|error| {
                tracing::error!(%error, "Failed to serialize custom entity properties");
                Vec::new()
            });
            let data = vanilla_property_data();
            let all = vanilla_properties(&data).map(<[u8]>::to_vec).chain(custom);
            all.filter_map(|data| write_packet(&SyncEntityPropertyPacket::with_data(data), codec)).collect()
        })
    }

    /// Tells a client which entities there are
    pub fn identifier_packet(&self, codec: i32) -> Option<Bytes> {
        let packets = self.written(&self.identifier_packet, codec, || {
            let vanilla = vanilla_identifiers();
            let data = self.entity_identifier_data(&vanilla).unwrap_or_else(|error| {
                tracing::error!(%error, "Failed to serialize custom entity identifiers");
                vanilla.to_vec()
            });
            write_packet(&AvailableEntityIdentifiersPacket::with_data(data), codec).into_iter().collect()
        });
        packets.first().cloned()
    }

    /// Keeps the packets, but only once nothing can be registered anymore that belongs into them
    fn written(&self, packets: &WrittenPackets, codec: i32, write: impl FnOnce() -> Vec<Bytes>) -> Arc<[Bytes]> {
        if self.is_frozen() { packets.get(codec, write) } else { write().into() }
    }

    /// Appends registered custom definitions to the vanilla Bedrock entity
    /// identifier registry sent during login. This is Java's
    /// `BEDROCK_ENTITY_IDENTIFIERS` update in `EntityUtils`.
    pub fn entity_identifier_data(&self, vanilla_data: &[u8]) -> Result<Vec<u8>, String> {
        if self.custom_definitions.read().is_empty() {
            return Ok(vanilla_data.to_vec());
        }
        let mut input = vanilla_data;
        let identifiers: nbtx::Value =
            nbtx::from_net_bytes(&mut input).map_err(|error| error.to_string())?;
        let mut root = identifiers
            .into_compound()
            .map_err(|_| "entity identifier registry root is not a compound".to_string())?;
        let mut idlist = root
            .remove("idlist")
            .and_then(|value| value.into_list().ok())
            .ok_or_else(|| "entity identifier registry has no idlist".to_string())?;

        let definitions = self.custom_definitions.read();
        let mut runtime_ids = self.custom_runtime_ids.write();
        for definition in definitions.values() {
            let runtime_id = *runtime_ids.entry(definition.identifier().clone()).or_insert_with(|| {
                self.next_custom_runtime_id.fetch_add(1, Ordering::Relaxed)
            });
            let entry = nbtx::NbtMap::builder()
                .put_byte("hasSpawnEgg", 0)
                .put_string("id", definition.identifier().to_string())
                .put_byte("summonable", 1)
                .put_string("bid", "")
                .put_int("rid", runtime_id)
                .put_byte("experimental", 0)
                .build();
            idlist.push(nbtx::Value::Compound(entry.into_map()));
        }
        root.insert("idlist".to_string(), nbtx::Value::List(idlist));
        nbtx::to_net_bytes(&nbtx::Value::Compound(root)).map_err(|error| error.to_string())
    }

    /// Serializes one SyncEntityProperty payload per definition with properties.
    pub fn entity_property_data(&self) -> Result<Vec<Vec<u8>>, String> {
        self.definitions()
            .into_iter()
            .filter_map(|definition| properties_nbt(definition.as_ref()))
            .collect()
    }

    /// The properties that were added to the entity of the player
    pub fn player_property_data(&self) -> Option<Result<Vec<u8>, String>> {
        properties_nbt(self.get(&Identifier::minecraft("player").ok()?)?.as_ref())
    }
}

/// The network NBT for each entity of the game that has properties
fn vanilla_properties(data: &[u8]) -> impl Iterator<Item = &[u8]> {
    let number = |bytes: &[u8]| usize::from(u16::from_le_bytes([bytes[0], bytes[1]]));
    let mut rest = &data[2..];
    (0..number(data)).map(move |_| {
        let (data, after) = rest[2..].split_at(number(rest));
        rest = after;
        data
    })
}

/// What the Bedrock client accepts as a property
fn validate_property(property: &EntityPropertyDescriptor) -> Result<(), DefinitionRegistrationError> {
    // An identifier allows more characters than the name of a property
    let name = property.identifier().to_string();
    let valid_char = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "_.:-".contains(c);
    if !name.contains(':') || !name.chars().all(valid_char) {
        return Err(DefinitionRegistrationError::InvalidPropertyName(property.identifier().clone()));
    }
    match property {
        EntityPropertyDescriptor::Int { min, max, .. } if *min < -1_000_000 || *max > 1_000_000 => {
            tracing::warn!(
                "Using int entity properties with min / max values larger than +- 1 million is not recommended!"
            );
        }
        EntityPropertyDescriptor::Enum { values, .. } => {
            if values.len() > 16 {
                return Err(DefinitionRegistrationError::TooManyEnumValues(property.identifier().clone()));
            }
            if let Some(value) = values.iter().find(|value| !valid_enum_value(value)) {
                return Err(DefinitionRegistrationError::InvalidEnumValue(
                    property.identifier().clone(),
                    value.clone(),
                ));
            }
        }
        _ => {}
    }
    Ok(())
}

fn valid_enum_value(value: &str) -> bool {
    value.len() <= 32
        && value.starts_with(|c: char| c.is_ascii_alphabetic())
        && value.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn properties_nbt(definition: &dyn GeyserEntityDefinition) -> Option<Result<Vec<u8>, String>> {
    let properties = definition.properties();
    if properties.is_empty() {
        return None;
    }
    let entries =
        properties.iter().map(|property| nbtx::Value::Compound(property_nbt(property).into_map())).collect();
    let data = nbtx::NbtMap::builder()
        .put_list("properties", entries)
        .put_string("type", definition.identifier().to_string())
        .build();
    Some(nbtx::to_net_bytes(&nbtx::Value::Compound(data.into_map())).map_err(|error| error.to_string()))
}

fn property_nbt(property: &EntityPropertyDescriptor) -> nbtx::NbtMap {
    match property {
        EntityPropertyDescriptor::Boolean { identifier, .. } => nbtx::NbtMap::builder()
            .put_string("name", identifier.to_string())
            .put_int("type", 2)
            .build(),
        EntityPropertyDescriptor::Int { identifier, min, max, .. } => nbtx::NbtMap::builder()
            .put_string("name", identifier.to_string())
            .put_int("min", *min)
            .put_int("max", *max)
            .put_int("type", 0)
            .build(),
        EntityPropertyDescriptor::Float { identifier, min, max, .. } => nbtx::NbtMap::builder()
            .put_string("name", identifier.to_string())
            .put_float("min", *min)
            .put_float("max", *max)
            .put_int("type", 1)
            .build(),
        EntityPropertyDescriptor::Enum { identifier, values, .. } => nbtx::NbtMap::builder()
            .put_string("name", identifier.to_string())
            .put_list(
                "enum",
                values.iter().cloned().map(nbtx::Value::String).collect(),
            )
            .put_int("type", 3)
            .build(),
    }
}

impl EntityDefinitionProvider for BedrockEntityDefinitionRegistry {
    fn definition(&self, identifier: &Identifier) -> Arc<dyn GeyserEntityDefinition> {
        self.get(identifier).unwrap_or_else(|| {
            Arc::new(BedrockEntityDefinition::unregistered(identifier.clone()))
        })
    }

    fn custom_definition(
        &self,
        identifier: &Identifier,
    ) -> Result<Arc<CustomEntityDefinition>, CustomEntityDefinitionError> {
        if identifier.is_vanilla() {
            return Err(CustomEntityDefinitionError::VanillaNamespace(
                identifier.clone(),
            ));
        }
        if let Some(existing) = self.unregistered_custom.read().get(identifier).cloned() {
            return Ok(existing);
        }
        let mut pending = self.unregistered_custom.write();
        Ok(pending
            .entry(identifier.clone())
            .or_insert_with(|| {
                Arc::new(
                    CustomEntityDefinition::new_unregistered(identifier.clone())
                        .expect("already validated namespace"),
                )
            })
            .clone())
    }
}

impl EntityDefinitionRegistrar for BedrockEntityDefinitionRegistry {
    fn entities(&self) -> Vec<Arc<dyn GeyserEntityDefinition>> {
        self.definitions()
    }
    fn custom_entities(&self) -> Vec<Arc<dyn GeyserEntityDefinition>> {
        self.custom_definitions()
    }
    fn register_custom(
        &self,
        definition: Arc<CustomEntityDefinition>,
    ) -> Result<Arc<dyn GeyserEntityDefinition>, String> {
        let canonical = self
            .custom_definition(definition.identifier())
            .map_err(|error| error.to_string())?;
        if !Arc::ptr_eq(&canonical, &definition) {
            return Err(format!(
                "custom definition {} was not created by CustomEntityDefinition::of",
                definition.identifier()
            ));
        }
        self.register_custom(canonical)
            .map(|definition| definition as Arc<dyn GeyserEntityDefinition>)
            .map_err(|error| error.to_string())
    }
}

impl geyserite_api::EntityPropertyRegistrar for BedrockEntityDefinitionRegistry {
    fn properties(&self, entity_identifier: &Identifier) -> Vec<EntityPropertyDescriptor> {
        self.get(entity_identifier)
            .map(|definition| definition.properties().to_vec())
            .unwrap_or_default()
    }

    fn register_property(
        &self,
        entity_identifier: &Identifier,
        property: EntityPropertyDescriptor,
    ) -> Result<EntityPropertyDescriptor, String> {
        BedrockEntityDefinitionRegistry::register_property(self, entity_identifier, property)
            .map_err(|error| error.to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DefinitionRegistrationError {
    ExpectedVanilla(Identifier),
    ExpectedCustom(Identifier),
    Duplicate(Identifier),
    UnknownDefinition(Identifier),
    VanillaProperty(Identifier),
    DuplicateProperty(Identifier),
    TooManyProperties(Identifier),
    InvalidPropertyName(Identifier),
    TooManyEnumValues(Identifier),
    InvalidEnumValue(Identifier, String),
    Frozen,
}

impl std::fmt::Display for DefinitionRegistrationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ExpectedVanilla(identifier) => write!(
                formatter,
                "expected vanilla entity definition: {identifier}"
            ),
            Self::ExpectedCustom(identifier) => write!(
                formatter,
                "custom entity definition cannot use minecraft namespace: {identifier}"
            ),
            Self::Duplicate(identifier) => write!(
                formatter,
                "entity definition already registered: {identifier}"
            ),
            Self::UnknownDefinition(identifier) => {
                write!(formatter, "unknown Bedrock entity definition: {identifier}")
            }
            Self::VanillaProperty(identifier) => {
                write!(formatter, "custom entity property cannot use minecraft namespace: {identifier}")
            }
            Self::DuplicateProperty(identifier) => {
                write!(formatter, "entity property is already registered: {identifier}")
            }
            Self::TooManyProperties(identifier) => {
                write!(formatter, "entity definition has more than 32 properties: {identifier}")
            }
            Self::InvalidPropertyName(identifier) => {
                write!(formatter, "entity property name may only contain a-z, 0-9, '_', '.', ':' and '-': {identifier}")
            }
            Self::TooManyEnumValues(identifier) => {
                write!(formatter, "enum property {identifier} has more than 16 values")
            }
            Self::InvalidEnumValue(identifier, value) => write!(
                formatter,
                "enum property {identifier} has the value {value}, but values start with a letter, \
                 contain only letters, digits and underscores and have at most 32 characters"
            ),
            Self::Frozen => write!(formatter, "entity definitions are frozen after startup"),
        }
    }
}

impl std::error::Error for DefinitionRegistrationError {}

#[cfg(test)]
mod tests {
    use super::*;
    use geyserite_api::{entity_definition_of, install_entity_definition_provider};
    use serial_test::serial;

    #[test]
    fn custom_definitions_are_registered_once_and_then_frozen() {
        let registry = BedrockEntityDefinitionRegistry::new();
        let definition = Arc::new(
            CustomEntityDefinition::new_unregistered(
                Identifier::parse("test:strawberry_cow").unwrap(),
            )
            .unwrap(),
        );
        let registered = registry.register_custom(definition.clone()).unwrap();
        assert!(registered.registered());
        assert_eq!(registry.custom_definitions().len(), 1);
        assert!(matches!(
            registry.register_custom(definition.clone()),
            Err(DefinitionRegistrationError::Duplicate(_))
        ));
        registry.freeze();
        let other = Arc::new(
            CustomEntityDefinition::new_unregistered(Identifier::parse("test:other").unwrap())
                .unwrap(),
        );
        assert!(matches!(
            registry.register_custom(other),
            Err(DefinitionRegistrationError::Frozen)
        ));
    }

    #[test]
    #[serial]
    fn provider_returns_the_same_custom_definition_for_one_identifier() {
        let registry = Arc::new(BedrockEntityDefinitionRegistry::new());
        install_entity_definition_provider(registry.clone());
        let first = CustomEntityDefinition::parse("test:canonical").unwrap();
        let second = CustomEntityDefinition::parse("test:canonical").unwrap();
        assert!(Arc::ptr_eq(&first, &second));
        registry.register_custom(first.clone()).unwrap();
        assert!(second.registered());
        let looked_up = entity_definition_of(second.identifier()).unwrap();
        assert_eq!(looked_up.identifier(), second.identifier());
        assert!(looked_up.registered());
    }

    #[test]
    fn properties_keep_full_definitions_until_the_registry_is_frozen() {
        let registry = BedrockEntityDefinitionRegistry::new();
        let identifier = Identifier::parse("test:properties").unwrap();
        let definition = Arc::new(CustomEntityDefinition::new_unregistered(identifier.clone()).unwrap());
        registry.register_custom(definition.clone()).unwrap();

        let descriptor = EntityPropertyDescriptor::Int {
            identifier: Identifier::parse("test:age").unwrap(),
            default: 2,
            min: 0,
            max: 3,
        };
        let registered = geyserite_api::EntityPropertyRegistrar::register_property(
            &registry,
            &identifier,
            descriptor.clone(),
        )
        .unwrap();
        assert_eq!(registered, descriptor);
        assert_eq!(*definition.properties(), [descriptor]);

        registry.freeze();
        assert!(geyserite_api::EntityPropertyRegistrar::register_property(
            &registry,
            &identifier,
            EntityPropertyDescriptor::Boolean {
                identifier: Identifier::parse("test:late").unwrap(),
                default: false,
            },
        )
        .is_err());
    }

    #[test]
    fn properties_the_client_cannot_read_are_rejected() {
        let registry = BedrockEntityDefinitionRegistry::new();
        let entity = Identifier::parse("test:checked").unwrap();
        let definition = CustomEntityDefinition::new_unregistered(entity.clone()).unwrap();
        registry.register_custom(Arc::new(definition)).unwrap();
        let register = |name: &str, values: Vec<String>| {
            registry.register_property(
                &entity,
                EntityPropertyDescriptor::Enum {
                    identifier: Identifier::parse(name).unwrap(),
                    default: values[0].clone(),
                    values,
                },
            )
        };
        let numbered = |count: usize| (0..count).map(|i| format!("Value_{i}")).collect::<Vec<_>>();

        assert!(register("test:sixteen", numbered(16)).is_ok());
        assert!(matches!(
            register("test:seventeen", numbered(17)),
            Err(DefinitionRegistrationError::TooManyEnumValues(_))
        ));
        for value in ["", "1st", "with space", "a-b", &"x".repeat(33)] {
            assert!(matches!(
                register("test:value", vec![value.to_string()]),
                Err(DefinitionRegistrationError::InvalidEnumValue(..))
            ));
        }
        assert!(register("test:longest", vec!["x".repeat(32)]).is_ok());
        assert!(matches!(
            register("test:with/slash", numbered(1)),
            Err(DefinitionRegistrationError::InvalidPropertyName(_))
        ));
        assert!(matches!(
            register("test:sixteen", numbered(1)),
            Err(DefinitionRegistrationError::DuplicateProperty(_))
        ));
    }

    #[test]
    fn the_packets_are_kept_once_nothing_can_be_added() {
        // The fields can be in any order
        let nbt = |mut data: &[u8]| nbtx::from_net_bytes::<nbtx::Value, _>(&mut data).unwrap();
        let registry = BedrockEntityDefinitionRegistry::new();
        let property_data = vanilla_property_data();
        let vanilla: Vec<_> = vanilla_properties(&property_data).collect();
        assert_eq!(vanilla.len(), 10);
        assert_eq!(2 + vanilla.iter().map(|data| data.len() + 2).sum::<usize>(), property_data.len());
        let before = registry.property_packets(2259);
        for (packet, data) in before.iter().zip(vanilla) {
            // The id of 165 takes two bytes
            assert_eq!((&packet[..2], &packet[2..]), (&[165, 1][..], data));
        }
        assert_eq!(registry.identifier_packet(2259).unwrap()[..], [&[119], &vanilla_identifiers()[..]].concat());

        let identifier = Identifier::parse("test:entity").unwrap();
        let definition = CustomEntityDefinition::new_unregistered(identifier.clone()).unwrap();
        registry.register_custom(Arc::new(definition)).unwrap();
        let property = EntityPropertyDescriptor::Float {
            identifier: Identifier::parse("test:size").unwrap(),
            default: 1.0,
            min: 0.0,
            max: 2.0,
        };
        registry.register_property(&identifier, property).unwrap();
        registry.freeze();
        for _ in 0..2 {
            let packets = registry.property_packets(2259);
            assert_eq!(packets[..10], before[..]);
            assert_eq!(nbt(&packets[10][2..]), nbt(&registry.entity_property_data().unwrap()[0]));
            assert!(Arc::ptr_eq(&packets, &registry.property_packets(2259)));
            let identifiers = registry.identifier_packet(2259).unwrap();
            assert_eq!(nbt(&identifiers[1..]), nbt(&registry.entity_identifier_data(&vanilla_identifiers()).unwrap()));
            assert_eq!(identifiers.as_ptr(), registry.identifier_packet(2259).unwrap().as_ptr());
        }
    }

    #[test]
    fn custom_definition_and_property_schema_serialize_for_bedrock_login() {
        let registry = BedrockEntityDefinitionRegistry::new();
        let identifier = Identifier::parse("test:serialized_entity").unwrap();
        let definition = Arc::new(CustomEntityDefinition::new_unregistered(identifier.clone()).unwrap());
        registry.register_custom(definition).unwrap();
        geyserite_api::EntityPropertyRegistrar::register_property(
            &registry,
            &identifier,
            EntityPropertyDescriptor::Float {
                identifier: Identifier::parse("test:scale_factor").unwrap(),
                default: 1.0,
                min: 0.0,
                max: 2.0,
            },
        )
        .unwrap();

        let data = registry
            .entity_identifier_data(&vanilla_identifiers())
            .unwrap();
        let mut input = data.as_slice();
        let root: nbtx::Value = nbtx::from_net_bytes(&mut input).unwrap();
        let idlist = root
            .as_compound()
            .unwrap()
            .get("idlist")
            .unwrap()
            .as_list()
            .unwrap();
        assert!(idlist.iter().any(|entry| {
            entry
                .as_compound()
                .and_then(|entry| entry.get("id"))
                .and_then(nbtx::Value::as_string)
                .is_some_and(|id| id == "test:serialized_entity")
        }));

        let property_data = registry.entity_property_data().unwrap();
        assert_eq!(property_data.len(), 1);
        let mut input = property_data[0].as_slice();
        let properties: nbtx::Value = nbtx::from_net_bytes(&mut input).unwrap();
        let property = properties
            .as_compound()
            .unwrap()
            .get("properties")
            .unwrap()
            .as_list()
            .unwrap()
            .first()
            .unwrap()
            .as_compound()
            .unwrap();
        assert_eq!(property.get("type").and_then(nbtx::Value::as_int), Some(&1));
        assert_eq!(property.get("min").and_then(nbtx::Value::as_float), Some(&0.0));
        assert_eq!(property.get("max").and_then(nbtx::Value::as_float), Some(&2.0));
    }
}
