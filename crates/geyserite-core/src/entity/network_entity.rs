//! The entities of the server, except for players
//!
//! Ported from: org/geysermc/geyser/entity/spawn/EntitySpawnContext.java

use std::sync::Arc;

use geyserite_api::{EntityPropertyValue, GeyserEntity, GeyserEntityDefinition, Identifier};
use geyserite_protocol_java::packets::clientbound::ClientboundAddEntityPacket;
use parking_lot::RwLock;
use uuid::Uuid;

use super::class::living::RabbitEntity;
use super::class::{Cx, DisplayBaseEntity, EntityClass, Rotation};
use super::{Entity, EntityBase, EntityDefinition, Vec3f};
use crate::session::GeyserSession;

/// An entity whose behavior comes from the class in its definition
pub struct NetworkEntity {
    base: EntityBase,
    definition: &'static EntityDefinition,
    /// Plugins and some of the classes can show it as another entity
    bedrock_definition: RwLock<Arc<dyn GeyserEntityDefinition>>,
    class: Box<dyn EntityClass>,
}

/// Where and how an entity is spawned
pub struct SpawnContext {
    pub definition: &'static EntityDefinition,
    pub bedrock_definition: Arc<dyn GeyserEntityDefinition>,
    pub java_id: i32,
    pub uuid: Uuid,
    pub position: Vec3f,
    pub motion: Vec3f,
    pub rotation: Rotation,
}

impl SpawnContext {
    pub fn new(definition: &'static EntityDefinition, position: Vec3f) -> Self {
        Self {
            definition,
            bedrock_definition: vanilla_definition(definition.identifier),
            // Java doesn't know the entity
            java_id: -1,
            uuid: Uuid::nil(),
            position,
            motion: Vec3f::zero(),
            rotation: Rotation::default(),
        }
    }

    pub fn from_packet(definition: &'static EntityDefinition, packet: &ClientboundAddEntityPacket) -> Self {
        Self {
            java_id: packet.entity_id,
            uuid: packet.uuid,
            motion: Vec3f::new(packet.velocity_x as f32, packet.velocity_y as f32, packet.velocity_z as f32),
            rotation: Rotation { yaw: packet.yaw, pitch: packet.pitch, head_yaw: packet.head_yaw },
            ..Self::new(definition, Vec3f::new(packet.x as f32, packet.y as f32, packet.z as f32))
        }
    }

    /// For an entity that only exists on Bedrock, next to the one of Java
    pub fn inherited(definition: &'static EntityDefinition, parent: &EntityBase, position: Vec3f) -> Self {
        Self {
            motion: parent.motion(),
            rotation: Rotation { yaw: parent.yaw(), pitch: parent.pitch(), head_yaw: parent.head_yaw() },
            ..Self::new(definition, position)
        }
    }
}

/// All definitions of vanilla are registered before the first session starts.
pub fn vanilla_definition(identifier: &str) -> Arc<dyn GeyserEntityDefinition> {
    let identifier = Identifier::parse(identifier).expect("the identifiers of vanilla are valid");
    crate::geyser::Geyser::instance()
        .entity_definitions()
        .get(&identifier)
        .expect("all entities of vanilla are registered")
}

impl NetworkEntity {
    pub fn new(session: &GeyserSession, context: SpawnContext) -> Arc<Self> {
        let geyser_id = session.entity_cache().read().next_entity_id();
        let base = EntityBase::with_position(geyser_id, context.position);
        base.set_entity_id(context.java_id);
        base.set_uuid(context.uuid);
        base.set_motion(context.motion);
        base.set_rotation(context.rotation.yaw, context.rotation.pitch, context.rotation.head_yaw);
        base.set_offset(context.definition.offset);
        base.register_entity_properties(context.bedrock_definition.properties());

        let entity = Arc::new(Self {
            base,
            definition: context.definition,
            bedrock_definition: RwLock::new(context.bedrock_definition),
            class: (context.definition.class)(),
        });
        entity.class.initialize_metadata(Cx::new(session, entity.as_ref()));
        entity
    }

    /// Shows it as another entity of Bedrock the next time it is spawned.
    pub fn set_bedrock_definition(&self, definition: Arc<dyn GeyserEntityDefinition>) {
        *self.bedrock_definition.write() = definition;
    }
}

impl Entity for NetworkEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn class(&self) -> &dyn EntityClass {
        self.class.as_ref()
    }

    fn definition(&self) -> &'static EntityDefinition {
        self.definition
    }

    fn as_network_entity(&self) -> Option<&NetworkEntity> {
        Some(self)
    }

    fn bedrock_definition(&self) -> Arc<dyn GeyserEntityDefinition> {
        self.bedrock_definition.read().clone()
    }

    fn bedrock_position(&self) -> Vec3f {
        let position = self.base.position().up(self.bedrock_offset());
        // Java moves the text, and not the entity
        match self.class.find::<DisplayBaseEntity>() {
            Some(display) => position.add(display.translation()),
            None => position,
        }
    }

    fn standard_display_name(&self, locale: &str) -> String {
        if self.class.find::<RabbitEntity>().is_some_and(RabbitEntity::is_killer_bunny) {
            return crate::text::MinecraftLocale::get_locale_string("entity.minecraft.killer_bunny", locale);
        }
        crate::util::entity_utils::translated_entity_name(self.definition.entity_type, locale)
    }
}

/// What plugins can do with an entity
impl GeyserEntity for NetworkEntity {
    fn java_id(&self) -> i32 {
        self.base.entity_id()
    }

    fn geyser_id(&self) -> u64 {
        self.base.geyser_id()
    }

    fn uuid(&self) -> Uuid {
        self.base.uuid()
    }

    fn definition(&self) -> Arc<dyn GeyserEntityDefinition> {
        self.bedrock_definition.read().clone()
    }

    fn position(&self) -> geyserite_api::Vector3f {
        let Vec3f { x, y, z } = self.base.position();
        geyserite_api::Vector3f::new(x, y, z)
    }

    fn update_property(&self, identifier: &Identifier, value: Option<EntityPropertyValue>) -> Result<(), String> {
        self.base.update_entity_property(identifier, value).map_err(|error| error.to_string())
    }
}
