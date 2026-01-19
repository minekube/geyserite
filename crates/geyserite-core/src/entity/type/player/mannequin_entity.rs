//! Mannequin entity (decorative player entity)
//!
//! Ported from: org/geysermc/geyser/entity/type/player/MannequinEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/player/MannequinEntity.java

use crate::entity::r#type::player::AvatarEntity;
use crate::entity::EntityDefinition;
use crate::session::GeyserSession;
use bedrock_protocol_rs::types::Vec3;
use geyserite_protocol_java::data::game::entity::metadata::EntityMetadata;
use geyserite_protocol_java::data::game::entity::player::ResolvableProfile;
use uuid::Uuid;

/// Mannequin entity for decorative purposes
///
/// Player list management for skin loading is now handled by SkinManager.sendSkinPacket()
/// instead of being managed here directly.
pub struct MannequinEntity {
    base: AvatarEntity,
    display_name: String,
}

impl MannequinEntity {
    /// Creates a new mannequin entity
    pub fn new(
        session: &GeyserSession,
        entity_id: i32,
        geyser_id: i64,
        uuid: Uuid,
        definition: EntityDefinition,
        position: Vec3,
        motion: Vec3,
        yaw: f32,
        pitch: f32,
        head_yaw: f32,
    ) -> Self {
        Self {
            base: AvatarEntity::new(
                session,
                entity_id,
                geyser_id,
                uuid,
                definition,
                position,
                motion,
                yaw,
                pitch,
                head_yaw,
                String::new(),
            ),
            display_name: String::new(),
        }
    }

    /// Sets the profile and resolves skin
    ///
    /// Simplified in upstream commit c8ccaf272 to not directly manage PlayerList.
    /// The PlayerList add/remove for skin loading is now handled by SkinManager.sendSkinPacket().
    pub fn set_profile(&mut self, entity_metadata: &EntityMetadata<ResolvableProfile>) {
        // Just set the skin - SkinManager handles player list management now
        self.base.set_skin(entity_metadata.value(), true);
    }

    /// Gets the display name
    pub fn get_display_name(&self) -> &str {
        &self.display_name
    }

    /// Whether this entity is listed on the player list
    ///
    /// Mannequin entities are never listed on the player list.
    /// Added in upstream commit c8ccaf272 to handle skin packet sending correctly.
    pub fn is_listed(&self) -> bool {
        false
    }

    /// Sets the description
    ///
    /// Not yet implemented in upstream Java Geyser either.
    /// When implemented, this should display a description text component.
    pub fn set_description(&mut self, _entity_metadata: &EntityMetadata<Option<String>>) {
        // Not yet implemented upstream - see Java MannequinEntity.setDescription()
    }
}
