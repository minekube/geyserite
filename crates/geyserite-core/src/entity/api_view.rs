//! Entities as extensions see them
//!
//! Ported from: org/geysermc/geyser/api/entity/type/GeyserEntity.java
//! Ported from: org/geysermc/geyser/api/entity/type/player/GeyserAvatarEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/c1372cfba/api/src/main/java/org/geysermc/geyser/api/entity/type/GeyserEntity.java

use std::sync::{Arc, Weak};

use bedrock_protocol_rs::packet::{EmoteFlag, EmotePacket, EntityProperties, SetEntityDataPacket};
use geyserite_api::{
    EntityPropertyUpdate, GeyserAvatarEntity, GeyserEntity, GeyserEntityDataValue, GeyserEntityDefinition,
    GeyserPlayerEntity, Identifier, Vector3f,
};
use uuid::Uuid;

use super::class::{AvatarEntity, Cx, PlayerClass};
use super::{data_behavior, Entity};
use crate::session::{EntityRef, GeyserSession};

/// An entity together with the session it belongs to. It always tells how the entity is right now.
pub struct EntityApiView {
    /// Extensions and the camera keep entities, which must not keep the session of a player who left
    session: Weak<GeyserSession>,
    entity: Arc<dyn Entity>,
    is_own_player: bool,
}

impl EntityApiView {
    pub fn new(session: &GeyserSession, entity: &EntityRef) -> Self {
        match entity {
            EntityRef::SessionPlayer(_) => Self::own_player(session),
            EntityRef::Cached(entity) => Self::other(session, entity.clone()),
        }
    }

    pub fn own_player(session: &GeyserSession) -> Self {
        Self { session: session.weak(), entity: session.shared_player_entity(), is_own_player: true }
    }

    pub fn other(session: &GeyserSession, entity: Arc<dyn Entity>) -> Self {
        Self { session: session.weak(), entity, is_own_player: false }
    }

    /// The entity, if it isn't the player of the session
    pub(crate) fn as_cached(&self) -> Option<&Arc<dyn Entity>> {
        (!self.is_own_player).then_some(&self.entity)
    }

    /// Whether it is the own player of the given session
    pub(crate) fn is_player_of(&self, session: &GeyserSession) -> bool {
        self.is_own_player && std::ptr::eq(self.entity.base(), session.player_entity().base())
    }

    fn session(&self) -> Result<Arc<GeyserSession>, String> {
        self.session.upgrade().ok_or_else(|| "The player of this entity left".to_owned())
    }

    fn mark_dirty(&self, session: &GeyserSession) {
        session.entity_cache().read().mark_dirty(self.entity.clone());
    }
}

/// The passengers and the vehicle are kept as ids.
fn by_geyser_id(session: &GeyserSession, geyser_id: u64) -> Option<Arc<dyn GeyserEntity>> {
    if geyser_id == session.player_entity().geyser_id() {
        return Some(Arc::new(EntityApiView::own_player(session)));
    }
    let entity = session.entity_cache().read().get_entity_by_geyser_id(geyser_id)?;
    Some(Arc::new(EntityApiView::other(session, entity)))
}

impl GeyserEntity for EntityApiView {
    fn java_id(&self) -> i32 {
        self.entity.entity_id()
    }

    fn geyser_id(&self) -> u64 {
        self.entity.geyser_id()
    }

    fn uuid(&self) -> Option<Uuid> {
        Some(self.entity.uuid()).filter(|uuid| !uuid.is_nil())
    }

    fn definition(&self) -> Arc<dyn GeyserEntityDefinition> {
        self.entity.bedrock_definition()
    }

    fn position(&self) -> Vector3f {
        let position = self.entity.position();
        Vector3f::new(position.x, position.y, position.z)
    }

    fn vehicle(&self) -> Option<Arc<dyn GeyserEntity>> {
        let session = self.session().ok()?;
        by_geyser_id(&session, self.entity.base().vehicle()?)
    }

    fn passengers(&self) -> Vec<Arc<dyn GeyserEntity>> {
        let Ok(session) = self.session() else { return Vec::new() };
        self.entity.base().passengers().into_iter().filter_map(|id| by_geyser_id(&session, id)).collect()
    }

    fn data_value(&self, data_type: &Identifier) -> Result<Option<GeyserEntityDataValue>, String> {
        data_behavior::value(self.entity.as_ref(), data_type)
    }

    fn data_override(&self, data_type: &Identifier) -> Result<Option<GeyserEntityDataValue>, String> {
        data_behavior::override_of(self.entity.as_ref(), data_type)
    }

    fn set_data_override(&self, data_type: &Identifier, value: Option<GeyserEntityDataValue>) -> Result<(), String> {
        let session = self.session()?;
        data_behavior::set_override(Cx::new(&session, self.entity.as_ref()), data_type, value)?;
        self.mark_dirty(&session);
        Ok(())
    }

    fn update_properties(&self, updates: Vec<EntityPropertyUpdate>, immediate: bool) -> Result<(), String> {
        let session = self.session()?;
        let base = self.entity.base();
        base.update_entity_properties(updates).map_err(|error| error.to_string())?;
        // Until it is spawned they have to wait, because they are a part of the spawn packet
        if !immediate || !base.is_valid() {
            self.mark_dirty(&session);
            return Ok(());
        }
        let (int_properties, float_properties) = base.drain_registered_entity_properties();
        if !int_properties.is_empty() || !float_properties.is_empty() {
            let mut packet = SetEntityDataPacket::new(base.geyser_id());
            packet.properties = EntityProperties { int_properties, float_properties };
            session.send_packet(&packet);
        }
        Ok(())
    }

    fn as_avatar(&self) -> Option<&dyn GeyserAvatarEntity> {
        self.entity.class().is::<AvatarEntity>().then_some(self)
    }

    fn as_player(&self) -> Option<&dyn GeyserPlayerEntity> {
        self.entity.class().is::<PlayerClass>().then_some(self)
    }
}

/// Only reachable through [`GeyserEntity::as_avatar`] for other entities
impl GeyserAvatarEntity for EntityApiView {
    fn show_emote(&self, emote_id: &str, silent: bool) {
        let Ok(session) = self.session() else { return };
        // The message would start with nothing if it has no name
        let has_name = self.is_own_player || self.entity.display_name(false, &session.locale()).is_some();
        let mut packet = EmotePacket::new(self.geyser_id(), emote_id);
        if silent || !has_name {
            packet.flags.insert(EmoteFlag::MuteEmoteChat);
        }
        session.send_packet(&packet);
    }
}

impl GeyserPlayerEntity for EntityApiView {}

#[cfg(test)]
mod tests;
