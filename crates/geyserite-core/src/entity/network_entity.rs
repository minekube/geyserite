//! The entities of the server, except for players
//!
//! Ported from: org/geysermc/geyser/entity/spawn/EntitySpawnContext.java

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

use geyserite_api::{GeyserEntityDefinition, Identifier};
use geyserite_protocol_java::packets::clientbound::ClientboundAddEntityPacket;
use uuid::Uuid;

use super::class::living::RabbitEntity;
use super::class::projectile::FishingHookEntity;
use super::class::{Cx, EntityClass, Rotation};
use super::{Entity, EntityBase, EntityDefinition, Vec3f, ENTITY_DEFINITIONS};
use crate::session::GeyserSession;

/// An entity whose behavior comes from the class in its definition
pub struct NetworkEntity {
    base: EntityBase,
    definition: &'static EntityDefinition,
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
    /// Every spawn looks for one several times
    static IDENTIFIERS: LazyLock<HashMap<&'static str, Identifier>> = LazyLock::new(|| {
        let all = ENTITY_DEFINITIONS.values().map(|definition| definition.identifier);
        all.filter(|identifier| !identifier.is_empty()).map(|identifier| (identifier, parse(identifier))).collect()
    });
    fn parse(identifier: &str) -> Identifier {
        Identifier::parse(identifier).expect("the identifiers of vanilla are valid")
    }

    let definitions = crate::geyser::Geyser::instance().entity_definitions();
    let definition = match IDENTIFIERS.get(identifier) {
        Some(identifier) => definitions.get(identifier),
        None => definitions.get(&parse(identifier)),
    };
    definition.expect("all entities of vanilla are registered")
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

        let usual = vanilla_definition(context.definition.identifier);
        if !Arc::ptr_eq(&usual, &context.bedrock_definition) {
            base.set_bedrock_definition(Some(context.bedrock_definition));
        }

        let entity = Arc::new(Self {
            base,
            definition: context.definition,
            class: (context.definition.class)(),
        });
        entity.class.initialize_metadata(Cx::new(session, entity.as_ref()));
        entity
    }

    /// Shows it as another entity of Bedrock the next time it is spawned. Plugins and some of the classes
    /// do that.
    pub fn set_bedrock_definition(&self, definition: Arc<dyn GeyserEntityDefinition>) {
        self.base.set_bedrock_definition(Some(definition));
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
        self.base.bedrock_definition().unwrap_or_else(|| vanilla_definition(self.definition.identifier))
    }

    fn bedrock_position_from(&self, position: Vec3f, offset: f32) -> Vec3f {
        let position = position.up(self.bedrock_offset_from(offset));
        self.class.find::<FishingHookEntity>().map_or(position, |hook| hook.above_lava(position))
    }

    fn standard_display_name(&self, locale: &str) -> String {
        if self.class.find::<RabbitEntity>().is_some_and(RabbitEntity::is_killer_bunny) {
            return crate::text::MinecraftLocale::get_locale_string("entity.minecraft.killer_bunny", locale);
        }
        crate::util::entity_utils::translated_entity_name(self.definition.entity_type, locale)
    }
}
