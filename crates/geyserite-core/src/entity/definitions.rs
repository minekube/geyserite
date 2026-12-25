//! What is known about the type of an entity
//!
//! Ported from: org/geysermc/geyser/entity/EntityTypeBase.java
//! Ported from: org/geysermc/geyser/entity/EntityTypeDefinition.java
//! Ported from: org/geysermc/geyser/entity/VanillaEntityType.java
//! Ported from: org/geysermc/geyser/entity/GeyserEntityType.java
//! Ported from: org/geysermc/geyser/entity/factory/EntityFactory.java

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

use geyserite_api::{EntityPropertyDescriptor, GeyserEntityDefinition, Identifier};
use geyserite_protocol_java::packets::clientbound::EntityMetadataValue;

pub use geyserite_protocol_java::data::EntityType as JavaEntityType;

use super::class::{Cx, EntityClass, Root};
use super::metadata::MetadataType;
use crate::network::unhandled_packets::log_failure;
use crate::registry::populator::conversion::ConversionHelper;
use super::network_entity::vanilla_definition;

/// Applies one metadata value. Returns the type it expects if it gets another one.
type Translator = Arc<dyn Fn(Cx, &EntityMetadataValue) -> Result<(), &'static str> + Send + Sync>;

/// Everything about a type of entity that is the same for all of them
#[derive(Clone)]
pub struct EntityDefinition {
    pub entity_type: JavaEntityType,
    java_identifier: Identifier,
    /// The entity it is on Bedrock
    pub identifier: &'static str,
    pub width: f32,
    pub height: f32,
    /// How much higher the position of the entity is on Bedrock
    pub offset: f32,
    pub properties: Vec<EntityPropertyDescriptor>,
    /// Creates the class with the behavior of the entity.
    pub class: fn() -> Box<dyn EntityClass>,
    /// The index is the one of the metadata on Java. Metadata without a use on Bedrock is `None`.
    translators: Vec<Option<Translator>>,
}

impl EntityDefinition {
    /// The entity for clients of this version, which may lack the usual one
    ///
    /// Ported from: `EntityTypeDefinition.versionedBedrockDefinition`
    pub fn identifier_for(&self, protocol_version: i32) -> &'static str {
        ConversionHelper::for_protocol_version(protocol_version)
            .and_then(|helper| ENTITY_DEFINITIONS.get(helper.remap_entity(self.entity_type)))
            .map_or(self.identifier, |definition| definition.identifier)
    }

    /// Ported from: `EntityTypeBase.translateMetadata`
    pub fn translate_metadata(&self, cx: Cx, index: u8, value: &EntityMetadataValue) {
        // Newer versions of Java can have more than we know
        let Some(Some(translator)) = self.translators.get(index as usize) else {
            return;
        };
        if let Err(expected) = translator(cx, value) {
            let name = self.entity_type.name();
            log_failure(
                cx.session,
                "ClientboundSetEntityDataPacket",
                format_args!("Metadata {index} of {name} should be a {expected}, but is {value:?}"),
            );
        }
    }
}

/// The type as extensions see it
impl geyserite_api::JavaEntityType for EntityDefinition {
    fn identifier(&self) -> &Identifier {
        &self.java_identifier
    }

    fn vanilla(&self) -> bool {
        true
    }

    fn width(&self) -> f32 {
        self.width
    }

    fn height(&self) -> f32 {
        self.height
    }

    fn default_bedrock_definition(&self) -> Option<Arc<dyn GeyserEntityDefinition>> {
        Some(vanilla_definition(self.identifier))
    }
}

/// Describes a class of entities, or a type if it is added to the table. A new one inherits all
/// metadata of its parent class, and only adds its own.
pub(super) struct Definition(EntityDefinition);

impl Definition {
    pub fn base() -> Self {
        Self(EntityDefinition {
            // Every type in the table replaces these three
            entity_type: JavaEntityType::Player,
            java_identifier: vanilla_identifier("player"),
            identifier: "",
            width: 0.0,
            height: 0.0,
            offset: 0.0,
            properties: Vec::new(),
            class: || Box::new(Root),
            translators: Vec::new(),
        })
    }

    pub fn inherit(&self) -> Self {
        // The identifier and the properties belong to one entity of Bedrock
        Self(EntityDefinition { identifier: "", properties: Vec::new(), ..self.0.clone() })
    }

    pub fn class<T: EntityClass + Default>(mut self) -> Self {
        self.0.class = || Box::<T>::default();
        self
    }

    pub fn identifier(mut self, identifier: &'static str) -> Self {
        self.0.identifier = identifier;
        self
    }

    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.0.width = width;
        self.0.height = height;
        self
    }

    pub fn offset(mut self, offset: f32) -> Self {
        self.0.offset = offset;
        self
    }

    pub fn property(mut self, property: EntityPropertyDescriptor) -> Self {
        self.0.properties.push(property);
        self
    }

    pub fn build(&self, entity_type: JavaEntityType) -> EntityDefinition {
        let mut definition = self.0.clone();
        definition.entity_type = entity_type;
        definition.java_identifier = vanilla_identifier(entity_type.name());
        if definition.identifier.is_empty() {
            definition.identifier = bedrock_identifier(entity_type);
        }
        definition
    }

    /// Adds the next metadata, which is handled by a method that only the class `T` has.
    pub fn add<T: EntityClass, V: 'static>(self, value: MetadataType<V>, setter: fn(&T, Cx, V)) -> Self {
        self.add_virtual(value, move |cx, value| {
            // The classes of the table inherit from each other like its definitions
            let class = cx.class().find::<T>().expect("the entity should have the class of its metadata");
            setter(class, cx, value);
        })
    }

    /// Adds the next metadata, which subclasses can handle in another way.
    pub fn add_virtual<V: 'static>(
        mut self,
        value: MetadataType<V>,
        setter: impl Fn(Cx, V) + Send + Sync + 'static,
    ) -> Self {
        self.0.translators.push(Some(Arc::new(move |cx, metadata| {
            setter(cx, (value.read)(metadata).ok_or(value.name)?);
            Ok(())
        })));
        self
    }

    /// The next metadata has no use on Bedrock
    pub fn skip(mut self) -> Self {
        self.0.translators.push(None);
        self
    }
}

/// The definitions of all entities of Java
#[derive(Default)]
pub struct EntityDefinitions {
    definitions: HashMap<JavaEntityType, EntityDefinition>,
}

impl EntityDefinitions {
    pub(super) fn add(&mut self, entity_type: JavaEntityType, definition: Definition) -> Definition {
        self.definitions.insert(entity_type, definition.build(entity_type));
        definition
    }

    pub fn get(&self, entity_type: JavaEntityType) -> Option<&EntityDefinition> {
        self.definitions.get(&entity_type)
    }

    pub fn get_by_id(&self, type_id: i32) -> Option<&EntityDefinition> {
        self.get(JavaEntityType::from_id(u32::try_from(type_id).ok()?)?)
    }

    pub fn by_java_identifier(&self, identifier: &str) -> Option<&EntityDefinition> {
        let name = identifier.strip_prefix("minecraft:")?;
        self.values().find(|definition| definition.entity_type.name() == name)
    }

    pub fn values(&self) -> impl Iterator<Item = &EntityDefinition> {
        self.definitions.values()
    }
}

/// Most entities have the same name on Bedrock.
fn bedrock_identifier(entity_type: JavaEntityType) -> &'static str {
    Box::leak(format!("minecraft:{}", entity_type.name()).into_boxed_str())
}

pub static ENTITY_DEFINITIONS: LazyLock<EntityDefinitions> = LazyLock::new(super::vanilla_entities::definitions);

pub fn vanilla_identifier(name: &str) -> Identifier {
    Identifier::parse(&format!("minecraft:{name}")).expect("the names of vanilla are valid")
}

pub fn boolean_property(name: &str, default: bool) -> EntityPropertyDescriptor {
    EntityPropertyDescriptor::Boolean { identifier: vanilla_identifier(name), default }
}

pub fn int_property(name: &str, min: i32, max: i32, default: i32) -> EntityPropertyDescriptor {
    EntityPropertyDescriptor::Int { identifier: vanilla_identifier(name), default, min, max }
}

/// The first value is the default
pub fn enum_property(name: &str, values: &[&str]) -> EntityPropertyDescriptor {
    let values: Vec<_> = values.iter().map(|value| value.to_string()).collect();
    EntityPropertyDescriptor::Enum { identifier: vanilla_identifier(name), default: values[0].clone(), values }
}
