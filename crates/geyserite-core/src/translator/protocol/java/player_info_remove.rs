//! Java PlayerInfoRemove translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerInfoRemoveTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerInfoRemoveTranslator.java
//!
//! Handles player removal from the tab list. This removes the player entity
//! from our cache, but the actual entity despawn is handled separately by
//! RemoveEntities packets.

use geyserite_protocol_java::packets::clientbound::ClientboundPlayerInfoRemovePacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::player_list_utils::batch_send_player_list_remove;

/// Translates Java player info remove packets
///
/// This removes player entities from the cache when they leave the server
/// or are otherwise removed from the player list.
///
/// Updated in upstream commit c8ccaf272 to only send remove packets for
/// entities that are actually listed (not for NPCs/skulls).
pub struct JavaPlayerInfoRemoveTranslator;

impl PacketTranslator<ClientboundPlayerInfoRemovePacket> for JavaPlayerInfoRemoveTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundPlayerInfoRemovePacket) {
        if let Some(list) = &session.extras().player_list {
            list.remove(&packet.profile_ids);
        }
        // Collect UUIDs to remove from tab list
        let mut tab_list_uuids = Vec::new();

        for uuid in &packet.profile_ids {
            // As the player entity is no longer present, we can remove the entry
            let player = session.entity_cache().write().remove_player(uuid);
            let Some(player) = player else {
                continue;
            };
            session.scoreboard().player_removed(&player);

            // Only unlist entities that are actually listed (c8ccaf272)
            // NPCs and skulls have is_listed() = false and should not send remove packets
            if !player.is_listed() {
                continue;
            }
            // Java forgets this. A skin that is sent a moment later would list the player again, for good
            player.set_listed(false);

            // Just remove the entity's player list status
            // Don't despawn the entity - the Java server will also take care of that
            let tab_list_uuid = player.tab_list_uuid();
            tab_list_uuids.push(tab_list_uuid);
            let username = player.username().unwrap_or_default().to_string();

            tracing::debug!(
                "Removed player {} from cache (UUID: {}, Tab UUID: {})",
                crate::privacy::runtime_detail(&username),
                crate::privacy::runtime_detail(uuid),
                crate::privacy::runtime_detail(&tab_list_uuid)
            );
        }

        // Send PlayerListPacket REMOVE to Bedrock client (if any players were removed)
        if !tab_list_uuids.is_empty() {
            batch_send_player_list_remove(session, tab_list_uuids);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use bedrock_protocol_rs::packet::{PlayerListAction, PlayerListPacket};
    use uuid::Uuid;

    use super::*;
    use crate::entity::{PlayerEntity, PlayerListing};
    use crate::skin::{manager, provider, Avatar};

    #[tokio::test(start_paused = true)]
    async fn a_late_skin_does_not_bring_a_player_back() {
        let session = GeyserSession::shared_for_test().await;
        let uuid = Uuid::from_u128(81);
        let player = Arc::new(PlayerEntity::new(81, uuid, Some("Alex".to_string()), None));
        session.entity_cache().write().add_player_entity(player.clone());
        player.set_listed(true);
        manager::send_skin_packet(&session, &Avatar::player(&player), &provider::determine_fallback_skin_data(uuid));
        let packet = ClientboundPlayerInfoRemovePacket { profile_ids: vec![uuid] };
        JavaPlayerInfoRemoveTranslator.translate(&session, packet);

        tokio::time::sleep(Duration::from_millis(200)).await;
        let last = session.take_sent::<PlayerListPacket>().pop().map(|packet| packet.action);
        assert!(matches!(last, Some(PlayerListAction::Remove(removed)) if removed == [uuid]));
    }

    /// Plugins refresh skins like that
    #[tokio::test(start_paused = true)]
    async fn a_late_skin_does_not_unlist_a_player_who_came_back() {
        let session = GeyserSession::shared_for_test().await;
        let uuid = Uuid::from_u128(82);
        // Nobody has seen them yet, so they have no entity
        let join = |entity_id| {
            let player = Arc::new(PlayerListing::new(entity_id, uuid, Some("Alex".to_string()), None));
            assert!(session.entity_cache().write().add_player(player.clone()));
            player.set_listed(true);
            player
        };
        let show_skin = |player: &Arc<PlayerListing>| {
            manager::send_skin_packet(&session, &Avatar::listed(player), &provider::determine_fallback_skin_data(uuid));
        };

        let old = join(82);
        JavaPlayerInfoRemoveTranslator
            .translate(&session, ClientboundPlayerInfoRemovePacket { profile_ids: vec![uuid] });
        let new = join(83);
        session.take_sent::<PlayerListPacket>();
        show_skin(&old);
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(session.take_sent::<PlayerListPacket>().is_empty());

        show_skin(&new);
        tokio::time::sleep(Duration::from_millis(200)).await;
        let sent = session.take_sent::<PlayerListPacket>();
        assert!(matches!(&sent[..], [packet] if matches!(packet.action, PlayerListAction::Add(_))));
    }
}
