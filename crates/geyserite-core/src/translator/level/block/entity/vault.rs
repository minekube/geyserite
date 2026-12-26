//! Ported from: org/geysermc/geyser/translator/level/block/entity/VaultBlockEntityTranslator.java

use nbtx::{FieldType, Value};

use super::{BlockEntityTranslator, BlockEntityType, Position};
use crate::item::parser::java_item_stack_to_bedrock;
use crate::level::block::BlockState;
use crate::session::GeyserSession;
use crate::util::entity_utils::EntityUtils;
use crate::util::nbt_map::{Compound, NbtMapExt};

pub struct VaultBlockEntityTranslator;

impl BlockEntityTranslator for VaultBlockEntityTranslator {
    /// Bedrock 1.21 does not send the position nor ID in the tag.
    fn block_entity_tag(
        &self,
        session: &GeyserSession,
        _: BlockEntityType,
        _: Position,
        java: Option<&Compound>,
        state: BlockState,
    ) -> Compound {
        let mut tag = Compound::new();
        self.translate_tag(session, &mut tag, java, state);
        tag
    }

    fn translate_tag(
        &self,
        session: &GeyserSession,
        bedrock: &mut Compound,
        java: Option<&Compound>,
        _: BlockState,
    ) {
        let Some(java) = java else { return };
        let empty = Compound::new();
        let shared = java.compound("shared_data").unwrap_or(&empty);
        let item = shared.compound("display_item").unwrap_or(&empty);
        let item = java_item_stack_to_bedrock(session, item);
        bedrock.insert("display_item".into(), Value::Compound(item));

        let players = shared.list("connected_players").iter().filter_map(|player| {
            let Value::IntArray(uuid) = player else { return None };
            let uuid = EntityUtils::uuid_from_int_array(uuid)?;
            let id = if uuid == session.player_uuid() {
                session.player_entity().geyser_id()
            } else {
                session.entity_cache().read().get_player(&uuid)?.geyser_id()
            };
            Some(Value::Long(id as i64))
        });
        bedrock.insert("connected_players".into(), Value::list(FieldType::Long, players.collect()));

        // Fill this in, since as of Java 1.21, Bedrock always seems to include it, but Java
        // assumes the default if it is not sent over the network
        let range = shared.number("connected_particles_range").unwrap_or(4.5);
        bedrock.insert("connected_particle_range".into(), Value::Float(range as f32));
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::*;

    #[tokio::test]
    async fn only_known_players_are_connected() {
        let session = GeyserSession::for_test().await;
        let own_id = session.player_entity().geyser_id() as i64;
        let player = |id| Value::IntArray(vec![0, 0, 0, id]);
        // Without a login the UUID of the own player is zero
        let players = Value::List(vec![player(0), player(1)]);
        let java = map([("shared_data", compound([("connected_players", players)]))]);
        let tag = translate_with(&session, "vault", &[], Some(java));
        assert_eq!(tag["connected_players"], Value::List(vec![Value::Long(own_id)]));
        assert_eq!(tag["connected_particle_range"], Value::Float(4.5));
        let Value::Compound(item) = &tag["display_item"] else { panic!("{tag:?}") };
        assert_eq!(item["Name"], Value::String("minecraft:air".to_string()));
    }
}
