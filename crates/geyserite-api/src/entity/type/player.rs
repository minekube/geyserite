//! Entities that look like a player
//!
//! Ported from: org/geysermc/geyser/api/entity/type/player/GeyserAvatarEntity.java
//! Ported from: org/geysermc/geyser/api/entity/type/player/GeyserPlayerEntity.java
//! Link: https://github.com/GeyserMC/Geyser/tree/c1372cfba/api/src/main/java/org/geysermc/geyser/api/entity/type/player

use super::GeyserEntity;

/// A player or a mannequin
pub trait GeyserAvatarEntity: GeyserEntity {
    /// Shows an emote, and writes in the chat who does it unless it is `silent`.
    fn show_emote(&self, emote_id: &str, silent: bool);
}

/// A player, which can be the one of the connection
pub trait GeyserPlayerEntity: GeyserAvatarEntity {}
