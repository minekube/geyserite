//! Java finish configuration translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaFinishConfigurationTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaFinishConfigurationTranslator.java
//!
//! Handles the transition from configuration phase to play phase.
//! This involves clearing player lists, sending crafting data, and resetting scoreboards.

use geyserite_protocol_java::{JavaProtocolError, ProtocolState};

use crate::inventory::recipe_util::CARTOGRAPHY_RECIPES;
use crate::util::inventory_utils::LAST_RECIPE_NET_ID;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::player_list_utils::batch_send_player_list_remove;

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
        use bedrock_protocol_rs::packet::CraftingDataPacket;
        use geyserite_protocol_java::packets::serverbound::ServerboundFinishConfigurationPacket;

        // From here on the ids of the game are used, so the answer has to be sent before, and
        // everything that waits for the handlers of extensions before the answer
        session.hand_over_packets();
        // Not locked meanwhile, as sending needs it too
        let downstream = session.downstream().read().clone();
        if let Some(downstream) = downstream {
            use crate::downstream_lifecycle_diagnostic::{
                record_downstream_lifecycle as record, DownstreamLifecycleEvent as Lifecycle,
            };
            let answered = downstream.in_state(|_| {
                downstream.send(&ServerboundFinishConfigurationPacket::new())?;
                record(Lifecycle::FinishConfigAckQueued);
                downstream.set_state_sync(ProtocolState::Game);
                Ok::<_, JavaProtocolError>(())
            });
            if answered.is_err() {
                // The connection is gone
                record(Lifecycle::DownstreamSendFailed);
                return;
            }
            record(Lifecycle::GameEntered);
        }

        // Clear the player list, as on Java the player list is cleared
        // after transitioning from config to play phase
        // First collect tab list UUIDs, then send remove packet, then clear cache
        let tab_list_uuids: Vec<uuid::Uuid> = {
            let entity_cache = session.entity_cache().read();
            entity_cache.all_players()
                .iter()
                .map(|p| p.tab_list_uuid())
                .collect()
        };

        batch_send_player_list_remove(session, tab_list_uuids);

        // Now clear the player entities from cache
        session.entity_cache().read().clear_players();

        // The server has sent its registries by now
        session.java_registry_cache().freeze();

        // Queue CraftingDataPacket to clear old recipes
        // Full recipe translation happens in update_recipes.rs when recipes are received
        // IMPORTANT: This must be queued, not sent immediately, because the client
        // must receive StartGame first. See Java's JavaFinishConfigurationTranslator
        // which calls queuePostStartGamePacket() instead of sendUpstreamPacket().
        // `queue_post_start_game_packet` already sends immediately instead of queueing once
        // StartGame has been sent (see its doc), matching Java's
        // `if (session.isSentSpawnPacket()) { sendPacket(...) } else { queuePostStartGamePacket(...) }`.
        let mut crafting_packet = CraftingDataPacket::with_clean(true);
        crafting_packet.crafting_data.extend(CARTOGRAPHY_RECIPES.iter().cloned());
        session.queue_post_start_game_packet(&crafting_packet);

        // Ported from: JavaFinishConfigurationTranslator (upstream commit
        // ba8eabb91e4efecbf8055b9570ed86ff71c893e8, "Fix stonecutter recipes being registered
        // multiple times (#6150)"). This packet is a reconfigure (e.g. a dimension-change
        // reconfigure cycle, not the initial login) once StartGame has already been sent. The
        // client's Bedrock crafting book was just wiped by the `cleanRecipes(true)` packet
        // above, so clear our recipe caches too - otherwise the recipes re-sent by the
        // upcoming JavaUpdateRecipesTranslator/JavaRecipeBookAddTranslator calls would be
        // treated as already-registered by the `has_java_recipe` dedup check and skipped,
        // silently losing recipes instead of duplicating them.
        //
        if session.sent_spawn_packet() {
            // The ones before are for the cartography recipes above
            session.set_last_recipe_net_id(LAST_RECIPE_NET_ID + 1);
            session.recipe_cache().clear_registered_recipes();
        }

        // The base recipes above were just sent, so the immediately-following
        // update packet can contain only its dynamic recipes. Later updates set this back true.
        session.set_clean_recipes_required(false);

        // Reset the scoreboard since configuration phase removes it
        session.scoreboard().reset(session);

        // Java also translates the armor trims here. We do that when they are sent, with the recipes.
        session.component_cache().write().resolve_components(&session.java_registries());

        session.custom_biome_cache().reconcile(session);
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

    #[tokio::test]
    async fn a_long_player_list_is_cleared_in_parts() {
        use bedrock_protocol_rs::packet::{PlayerListAction, PlayerListPacket};

        use crate::entity::PlayerEntity;

        let session = GeyserSession::for_test().await;
        for id in 1..=2001 {
            let player = PlayerEntity::new(id, uuid::Uuid::from_u128(id as u128), None, None);
            session.entity_cache().read().add_player_entity(std::sync::Arc::new(player));
        }
        JavaFinishConfigurationTranslator.translate(&session, ClientboundFinishConfigurationPacket);
        let removed = session.take_sent::<PlayerListPacket>();
        let removed = removed.iter().map(|packet| match &packet.action {
            PlayerListAction::Remove(uuids) => uuids.len(),
            action => panic!("{action:?}"),
        });
        assert_eq!(removed.collect::<Vec<_>>(), [1000, 1000, 1]);
        assert!(session.entity_cache().read().all_player_entities().is_empty());
    }

    #[tokio::test]
    async fn players_and_recipes_of_before_are_gone() {
        use crate::entity::PlayerEntity;
        use bedrock_protocol_rs::packet::{CraftingDataPacket, PlayerListAction, PlayerListPacket};

        let session = GeyserSession::for_test().await;
        let uuid = uuid::Uuid::from_u128(7);
        let player = PlayerEntity::new(7, uuid, Some("Alex".to_owned()), None);
        session.entity_cache().read().add_player_entity(std::sync::Arc::new(player));
        // Back in the configuration from the game
        session.set_sent_spawn_packet(true);
        session.set_last_recipe_net_id(90);

        JavaFinishConfigurationTranslator.translate(&session, ClientboundFinishConfigurationPacket);

        let [list] = &session.take_sent::<PlayerListPacket>()[..] else { panic!("one packet") };
        assert!(matches!(&list.action, PlayerListAction::Remove(uuids) if uuids[..] == [uuid]));
        assert!(session.entity_cache().read().all_player_entities().is_empty());
        let [recipes] = &session.take_sent::<CraftingDataPacket>()[..] else { panic!("one packet") };
        assert!(recipes.clean_recipes);
        assert_eq!(recipes.crafting_data.len(), CARTOGRAPHY_RECIPES.len());
        assert_eq!(session.last_recipe_net_id(), LAST_RECIPE_NET_ID + 1);
    }

    #[tokio::test(start_paused = true)]
    async fn a_late_skin_does_not_bring_a_player_of_the_last_server_back() {
        use std::{sync::Arc, time::Duration};

        use bedrock_protocol_rs::packet::{PlayerListAction, PlayerListPacket};

        use crate::entity::PlayerListing;
        use crate::skin::{manager, provider, Avatar};

        let session = GeyserSession::shared_for_test().await;
        let uuid = uuid::Uuid::from_u128(84);
        let player = Arc::new(PlayerListing::new(84, uuid, Some("Alex".to_owned()), None));
        assert!(session.entity_cache().write().add_player(player.clone()));
        player.set_listed(true);
        manager::send_skin_packet(&session, &Avatar::listed(&player), &provider::determine_fallback_skin_data(uuid));
        JavaFinishConfigurationTranslator.translate(&session, ClientboundFinishConfigurationPacket);

        tokio::time::sleep(Duration::from_millis(200)).await;
        let sent: Vec<_> = session.take_sent::<PlayerListPacket>().into_iter().map(|packet| packet.action).collect();
        // The skin comes after the list is cleared, and does not stay
        let [PlayerListAction::Remove(_), PlayerListAction::Add(_), PlayerListAction::Remove(removed)] = &sent[..] else {
            panic!("{sent:?}")
        };
        assert_eq!(removed[..], [uuid]);
    }

    #[test]
    fn test_cartography_recipes_match_java_recipe_util() {
        use bedrock_protocol_rs::packet::CraftingDataType;
        use uuid::Uuid;

        // Ported from: org/geysermc/geyser/inventory/recipe/RecipeUtil.java's
        // `CARTOGRAPHY_RECIPES` constant - exact UUIDs and net ID order.
        let expected = [
            ("8b36268c-1829-483c-a0f1-993b7156a8f2", 1u32),
            ("442d85ed-8272-4543-a6f1-418f90ded05d", 2),
            ("98c84b38-1085-46bd-b1ce-dd38c159e6cc", 3),
            ("602234e4-cac1-4353-8bb7-b1ebff70024b", 4),
        ];

        assert_eq!(CARTOGRAPHY_RECIPES.len(), expected.len());
        for (recipe, (uuid_str, net_id)) in CARTOGRAPHY_RECIPES.iter().zip(expected.iter()) {
            assert_eq!(recipe.recipe_type, CraftingDataType::Multi);
            assert_eq!(recipe.uuid, Uuid::parse_str(uuid_str).unwrap());
            assert_eq!(recipe.net_id, *net_id);
        }
    }

    #[test]
    fn test_cartography_recipe_net_ids_are_contiguous_from_one() {
        // The session's dynamic recipe net ID counter (`session.rs`'s `last_recipe_net_id` field
        // init, and the reset in this file's `translate()`) must start at
        // `CARTOGRAPHY_RECIPES.len() + 1` = 5, matching Java's
        // `new AtomicInteger(InventoryUtils.LAST_RECIPE_NET_ID + 1)`. This test pins the
        // invariant those two hardcoded `5`s depend on: exactly 4 entries, numbered 1-4.
        let net_ids: Vec<u32> = CARTOGRAPHY_RECIPES.iter().map(|r| r.net_id).collect();
        assert_eq!(net_ids, vec![1, 2, 3, 4]);
    }
}
