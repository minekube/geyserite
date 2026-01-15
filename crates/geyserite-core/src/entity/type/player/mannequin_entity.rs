//! Mannequin entity (decorative player entity)
//!
//! Ported from: org/geysermc/geyser/entity/type/player/MannequinEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/player/MannequinEntity.java

use crate::entity::r#type::player::AvatarEntity;
use crate::entity::EntityDefinition;
use crate::session::GeyserSession;
use crate::skin::SkinManager;
use crate::util::PlayerListUtils;
use bedrock_protocol_rs::types::Vec3;
use geyserite_protocol_java::protocol::data::game::entity::metadata::EntityMetadata;
use geyserite_protocol_java::protocol::data::game::entity::player::ResolvableProfile;
use uuid::Uuid;

/// Mannequin entity for decorative purposes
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
        position: Vec3<f32>,
        motion: Vec3<f32>,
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
    pub fn set_profile(&mut self, entity_metadata: &EntityMetadata<ResolvableProfile>) {
        PlayerListUtils::batch_send_player_list(
            &self.base.session(),
            &[SkinManager::build_cached_entry(&self.base.session(), self)],
            bedrock_protocol_rs::packet::PlayerListAction::Add,
        );

        let uuid = self.base.uuid();
        self.base.set_skin(entity_metadata.value(), true, move || {
            PlayerListUtils::batch_send_player_list(
                &self.base.session(),
                &[bedrock_protocol_rs::packet::PlayerListEntry { uuid }],
                bedrock_protocol_rs::packet::PlayerListAction::Remove,
            );
        });
    }

    /// Gets the display name
    pub fn get_display_name(&self) -> &str {
        &self.display_name
    }

    /// Sets the description (TODO: implement)
    pub fn set_description(&mut self, entity_metadata: &EntityMetadata<Option<String>>) {
        // TODO: implement description handling
    }
}
