//! Java finish configuration translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaFinishConfigurationTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaFinishConfigurationTranslator.java
//!
//! Handles the transition from configuration phase to play phase.
//! This involves clearing player lists, sending crafting data, and resetting scoreboards.

use bedrockrs_proto::v786::GamePackets;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Java finish configuration packet
///
/// Sent when the server finishes the configuration phase and is ready
/// to transition to the play phase.
#[derive(Debug, Clone)]
pub struct ClientboundFinishConfigurationPacket;

/// Translator for Java finish configuration packets
pub struct JavaFinishConfigurationTranslator;

impl PacketTranslator<ClientboundFinishConfigurationPacket> for JavaFinishConfigurationTranslator {
    fn translate(&self, session: &GeyserSession, _packet: ClientboundFinishConfigurationPacket) {
        // Clear the player list, as on Java the player list is cleared
        // after transitioning from config to play phase
        // First collect tab list UUIDs, then send remove packet, then clear cache
        let tab_list_uuids: Vec<uuid::Uuid> = {
            let entity_cache = session.entity_cache().read();
            entity_cache.all_player_entities()
                .iter()
                .map(|p| p.tab_list_uuid())
                .collect()
        };

        // Send PlayerListPacket with REMOVE action for all players
        if !tab_list_uuids.is_empty() {
            use bedrockrs_proto::v786::packets::PlayerListPacket;
            use bedrockrs_proto::v786::enums::PlayerListPacketType;
            use bedrockrs_proto::v786::GamePackets;

            let packet = PlayerListPacket {
                action: PlayerListPacketType::Remove {
                    remove_player_list: tab_list_uuids,
                },
            };
            session.send_upstream_packet(GamePackets::PlayerList(packet));
        }

        // Now clear the player entities from cache
        session.entity_cache().write().clear_player_entities();

        // Send CraftingDataPacket to clear old recipes
        // Full recipe translation happens in update_recipes.rs when recipes are received
        use bedrockrs_proto::v786::packets::CraftingDataPacket;
        let crafting_packet = CraftingDataPacket {
            crafting_entries: vec![],
            potion_mixes: vec![],
            container_mixes: vec![],
            material_reducers: vec![],
            clear_recipes: true,
        };
        session.queue_upstream_packet(GamePackets::CraftingData(crafting_packet));

        // Reset the scoreboard since configuration phase removes it
        session.scoreboard().reset();

        tracing::debug!("Finished configuration phase, transitioning to play");
    }
}

impl JavaFinishConfigurationTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaFinishConfigurationTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let _packet = ClientboundFinishConfigurationPacket;
    }
}
