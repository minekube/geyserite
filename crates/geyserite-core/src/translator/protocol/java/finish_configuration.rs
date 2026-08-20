//! Java finish configuration translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaFinishConfigurationTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaFinishConfigurationTranslator.java
//!
//! Handles the transition from configuration phase to play phase.
//! This involves clearing player lists, sending crafting data, and resetting scoreboards.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Recipes required to use the Bedrock cartography table (map extending/cloning/upgrading/
/// locking). Bedrock has no server-driven cartography recipe system of its own, so these four
/// `MultiRecipeData` entries - referencing fixed UUIDs from Bedrock's vanilla recipe list that
/// the client already ships with - must always be present in every `CraftingDataPacket` for the
/// cartography table UI to accept those actions at all.
///
/// Ported from: org/geysermc/geyser/inventory/recipe/RecipeUtil.java (`CARTOGRAPHY_RECIPES`
/// constant). Java computes these net IDs once, at class-load time, via
/// `MultiRecipeData.of(uuid, ++LAST_RECIPE_NET_ID)` starting from `LAST_RECIPE_NET_ID == 0`,
/// which deterministically yields net IDs 1-4 in list order (map extending, map cloning, map
/// upgrading, map locking) - hardcoded here to match that fixed, always-reproduced outcome
/// rather than threading a shared global counter through for a value that never changes.
static CARTOGRAPHY_RECIPES: once_cell::sync::Lazy<Vec<bedrock_protocol_rs::packet::RecipeData>> =
    once_cell::sync::Lazy::new(|| {
        use bedrock_protocol_rs::packet::RecipeData;
        use uuid::Uuid;

        [
            // Map extending
            ("8b36268c-1829-483c-a0f1-993b7156a8f2", 1u32),
            // Map cloning
            ("442d85ed-8272-4543-a6f1-418f90ded05d", 2),
            // Map upgrading
            ("98c84b38-1085-46bd-b1ce-dd38c159e6cc", 3),
            // Map locking
            ("602234e4-cac1-4353-8bb7-b1ebff70024b", 4),
        ]
        .into_iter()
        .map(|(uuid, net_id)| RecipeData {
            net_id,
            ..RecipeData::multi(Uuid::parse_str(uuid).expect("hardcoded cartography recipe UUID"))
        })
        .collect()
    });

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
        use bedrock_protocol_rs::packet::{CraftingDataPacket, PlayerListPacket};
        use geyserite_protocol_java::packet::RawPacket;
        use geyserite_protocol_java::packets::serverbound::ServerboundFinishConfigurationPacket;
        use bytes::BytesMut;

        tracing::info!("[CONFIG] Received FinishConfiguration from Java server");

        // NOTE: ClientInformation is sent later via send_java_client_settings() in login.rs
        // after we receive the Login packet and know the server's render distance.
        // We don't send it here to avoid race conditions with state transitions.

        // Send the acknowledgement packet to the Java server
        // This is required to transition from Configuration to Game state
        {
            let downstream = session.downstream().read();
            if let Some(ref ds) = *downstream {
                let client = ds.client();
                let ack = ServerboundFinishConfigurationPacket::new();
                let mut buf = BytesMut::new();
                ack.encode(&mut buf);
                let raw = RawPacket::new(ServerboundFinishConfigurationPacket::PACKET_ID, buf.freeze());

                tracing::debug!(
                    "[JAVA -> SERVER] Packet ID={} (0x{:02X}) Name=FinishConfiguration State=Configuration DataLen=0",
                    ServerboundFinishConfigurationPacket::PACKET_ID, ServerboundFinishConfigurationPacket::PACKET_ID
                );

                // Update atomic state immediately for lock-free reads
                ds.set_state_sync(geyserite_protocol_java::ProtocolState::Game);

                tokio::spawn({
                    let client = client.clone();
                    async move {
                        let mut client_guard = client.lock().await;
                        if client_guard.is_connected() {
                            // Send the ack and transition to Game state
                            if let Err(e) = client_guard.send_raw(&raw) {
                                tracing::error!("Failed to send FinishConfiguration ack: {}", e);
                            } else {
                                // Transition to Game state on the client
                                client_guard.set_state(geyserite_protocol_java::ProtocolState::Game);
                                tracing::info!("[JAVA] State transition: Configuration -> Game");
                            }
                        }
                    }
                });
            }
        }

        // Mark the session as logged in (this triggers StartGame packet in the handler loop)
        session.set_logged_in(true);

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
            let packet = PlayerListPacket::remove(tab_list_uuids);
            session.send_packet(&packet);
        }

        // Now clear the player entities from cache
        session.entity_cache().write().clear_player_entities();

        // Queue CraftingDataPacket to clear old recipes
        // Full recipe translation happens in update_recipes.rs when recipes are received
        // IMPORTANT: This must be queued, not sent immediately, because the client
        // must receive StartGame first. See Java's JavaFinishConfigurationTranslator
        // which calls queuePostStartGamePacket() instead of sendUpstreamPacket().
        // `queue_post_start_game_packet` already sends immediately instead of queueing once
        // StartGame has been sent (see its doc), matching Java's
        // `if (session.isSentSpawnPacket()) { sendPacket(...) } else { queuePostStartGamePacket(...) }`.
        //
        // Java also adds `Registries.POTION_MIXES.forVersion(...)` to this packet so the
        // Bedrock client accepts placing brewing ingredients into the brewing stand.
        //
        // TODO: `POTION_MIXES` is still unported here. `PotionMixRegistryLoader::load()`
        // (`registry/loader/potion_mix_registry_loader.rs`) is itself blocked - not on missing
        // per-version `ItemMappings` iteration (that now exists: `Registries::items().versions()`
        // + `.get(v)` covers Java's `Registries.items().entries()`) but on a real gap one layer
        // down: it needs each ingredient's Bedrock *aux/data value* (Java's
        // `ItemMapping.getBedrockData()`, used to distinguish e.g. which potion a
        // `minecraft:potion` item stack represents), and the `ItemMapping` type
        // `Registries::items()`/`session.item_mappings()` actually returns
        // (`registry/types.rs::ItemMapping`) has no such field - only
        // `registry/type/item_mapping.rs::ItemMapping` (the richer type
        // `translator/item.rs::ItemTranslator` uses for real Bedrock item translation) carries
        // `bedrock_data`. `recipe_book_add.rs::from_item()` documents this same gap (aux value
        // hardcoded to 0). Needs those two item-mapping representations reconciled - or the
        // richer one plumbed into `Registries::items()` - before potion mixes can be built.
        // `bedrock_protocol_rs::packet::CraftingDataPacket::potion_mix_data` is ready to receive
        // the data once it exists. Brewing-stand potion mixing is currently non-functional for
        // Bedrock players as a result; tracked separately, pre-existing gap.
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
        // Matches Java's `if (session.getStonecutterRecipes() != null)` guard: only clear if
        // recipes were actually received before (see `has_received_recipes` doc comment).
        if session.sent_spawn_packet() && session.recipe_cache().has_received_recipes() {
            // Java resets to `InventoryUtils.LAST_RECIPE_NET_ID + 1` = 5, reserving IDs 1-4 for
            // the always-sent `CARTOGRAPHY_RECIPES` above. Matches the session's initial value
            // (see `session.rs`'s `last_recipe_net_id` field init).
            session.set_last_recipe_net_id(5);
            session.recipe_cache().clear_registered_recipes();
        }

        // Reset the scoreboard since configuration phase removes it
        session.scoreboard().reset();

        tracing::debug!("[CONFIG] Finished configuration phase, session marked as logged in");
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
