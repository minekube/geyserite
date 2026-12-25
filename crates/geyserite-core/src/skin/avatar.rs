//! Who a skin is for
//!
//! Ported from: org/geysermc/geyser/entity/type/player/AvatarEntity.java

use std::sync::Arc;

use uuid::Uuid;

use super::provider::determine_fallback_skin_data;
use super::textures::Textures;
use crate::entity::{PlayerEntity, PlayerListing};
use crate::session::GeyserSession;

/// Everything the skin code has to know about someone who looks like a player
#[derive(Clone)]
pub struct Avatar {
    pub uuid: Uuid,
    pub username: String,
    pub geyser_id: u64,
    /// `None` if the server gave none, or none that could be used
    pub textures: Option<Arc<Textures>>,
    kind: Kind,
}

#[derive(Clone)]
enum Kind {
    Own,
    Player(Arc<PlayerListing>),
    /// Never in the player list
    Other,
}

impl Avatar {
    /// The player of this session
    pub fn own(session: &GeyserSession) -> Self {
        let player = session.player_entity();
        Self {
            uuid: player.base().uuid(),
            username: session.username(),
            geyser_id: player.geyser_id(),
            textures: player.textures(),
            kind: Kind::Own,
        }
    }

    pub fn player(player: &PlayerEntity) -> Self {
        Self::listed(player.listing())
    }

    /// Someone in the player list, who may have no entity
    pub fn listed(player: &Arc<PlayerListing>) -> Self {
        Self {
            uuid: player.uuid(),
            username: player.username().unwrap_or_default().to_string(),
            geyser_id: player.geyser_id(),
            textures: player.textures(),
            kind: Kind::Player(player.clone()),
        }
    }

    pub fn other(uuid: Uuid, username: String, geyser_id: u64, textures: Option<Arc<Textures>>) -> Self {
        Self { uuid, username, geyser_id, textures, kind: Kind::Other }
    }

    /// Ported from: `AvatarEntity.isListed`
    pub fn is_listed(&self) -> bool {
        match &self.kind {
            Kind::Player(player) => player.is_listed(),
            // Java Geyser never marks the own player as listed
            Kind::Own | Kind::Other => false,
        }
    }

    /// Whether the server has removed this player and added them again since.
    pub fn is_replaced(&self, session: &GeyserSession) -> bool {
        let Kind::Player(player) = &self.kind else { return false };
        let current = session.entity_cache().read().get_player(&self.uuid);
        current.is_some_and(|current| !Arc::ptr_eq(&current, player))
    }

    /// Ported from: `AvatarEntity.getSkinId`
    pub fn skin_id(&self) -> String {
        match self.textures.as_ref().and_then(|textures| textures.skin.as_ref()) {
            Some(skin) => skin.hash().to_string(),
            None => determine_fallback_skin_data(self.uuid).skin.texture_url.to_string(),
        }
    }
}
