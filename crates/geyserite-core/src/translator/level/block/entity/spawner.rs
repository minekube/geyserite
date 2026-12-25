//! Ported from: org/geysermc/geyser/translator/level/block/entity/SpawnerBlockEntityTranslator.java

use bedrock_protocol_rs::packet::UpdateBlockPacket;
use nbtx::Value;

use super::{constant_tag, BlockEntityTranslator, BlockEntityType, Position};
use crate::entity::definitions::ENTITY_DEFINITIONS;
use crate::level::block::BlockState;
use crate::session::GeyserSession;
use crate::util::nbt_map::{Compound, NbtMapExt};
use crate::util::with_namespace;

pub struct SpawnerBlockEntityTranslator;

impl BlockEntityTranslator for SpawnerBlockEntityTranslator {
    fn block_entity_tag(
        &self,
        session: &GeyserSession,
        _: BlockEntityType,
        position: Position,
        java: Option<&Compound>,
        state: BlockState,
    ) -> Compound {
        let mut tag = constant_tag("MobSpawner", position);
        let Some(java) = java else { return tag };
        let entity = java.compound("SpawnData").and_then(|data| data.compound("entity"));
        if entity.is_none_or(Compound::is_empty) {
            // Sending an empty EntityIdentifier to empty the spawner is ignored by the client, so
            // we send a whole new spawner!
            // Fixes https://github.com/GeyserMC/Geyser/issues/4214
            replace_block(session, position, state);
        }
        self.translate_tag(session, &mut tag, Some(java), state);
        tag
    }

    fn translate_tag(
        &self,
        _: &GeyserSession,
        bedrock: &mut Compound,
        java: Option<&Compound>,
        _: BlockState,
    ) {
        let Some(java) = java else { return };
        for key in [
            "MaxNearbyEntities",
            "RequiredPlayerRange",
            "SpawnCount",
            "MaxSpawnDelay",
            "Delay",
            "SpawnRange",
            "MinSpawnDelay",
        ] {
            if let Some(value) = java.get(key) {
                bedrock.insert(key.into(), value.clone());
            }
        }
        if let Some(data) = java.compound("SpawnData") {
            // As of 1.19.3, spawners can be empty
            let entity = data.compound("entity").map_or("", |entity| entity.string("id"));
            bedrock.insert("EntityIdentifier".into(), Value::String(entity.into()));
            if let Some(definition) = ENTITY_DEFINITIONS.by_java_identifier(&with_namespace(entity)) {
                bedrock.insert("DisplayEntityWidth".into(), Value::Float(definition.width));
                bedrock.insert("DisplayEntityHeight".into(), Value::Float(definition.height));
                bedrock.insert("DisplayEntityScale".into(), Value::Float(1.0));
            }
        }
        bedrock.insert("isMovable".into(), Value::Byte(1));
    }
}

/// Sets the block to air and back, because the client keeps some things if it's only updated
pub(super) fn replace_block(session: &GeyserSession, (x, y, z): Position, state: BlockState) {
    let Some(mappings) = session.block_mappings() else { return };
    let block = mappings.get_bedrock_block(state.java_id());
    for block in [&mappings.bedrock_air, block] {
        let mut packet = UpdateBlockPacket::new(x, y, z, block.runtime_id as u32);
        packet.flags.clear();
        session.send_packet(&packet);
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::*;

    #[tokio::test]
    async fn the_entity_has_its_size() {
        let entity = compound([("id", string("minecraft:zombified_piglin"))]);
        let java = map([
            ("SpawnData", compound([("entity", entity)])),
            ("Delay", Value::Short(20)),
            ("SpawnPotentials", Value::List(vec![])),
        ]);
        let expected = map([
            ("Delay", Value::Short(20)),
            ("EntityIdentifier", string("minecraft:zombified_piglin")),
            ("DisplayEntityWidth", Value::Float(0.6)),
            ("DisplayEntityHeight", Value::Float(1.95)),
            ("DisplayEntityScale", Value::Float(1.0)),
            ("isMovable", Value::Byte(1)),
        ]);
        assert_eq!(translate("spawner", &[], Some(java)).await, expected);
    }

    #[tokio::test]
    async fn the_entity_can_lack_its_namespace() {
        let entity = compound([("id", string("pig"))]);
        let java = map([("SpawnData", compound([("entity", entity)]))]);
        let tag = translate("spawner", &[], Some(java)).await;
        assert_eq!((&tag["EntityIdentifier"], &tag["DisplayEntityWidth"]), (&string("pig"), &Value::Float(0.9)));
    }

    #[tokio::test]
    async fn a_spawner_can_be_empty() {
        let java = map([("SpawnData", compound([("entity", compound([]))]))]);
        let expected = map([("EntityIdentifier", string("")), ("isMovable", Value::Byte(1))]);
        assert_eq!(translate("spawner", &[], Some(java)).await, expected);
    }
}
