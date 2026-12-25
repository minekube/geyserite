//! Ported from: org/geysermc/geyser/translator/level/block/entity/TrialSpawnerBlockEntityTranslator.java

use nbtx::Value;

use super::BlockEntityTranslator;
use crate::level::block::BlockState;
use crate::entity::definitions::ENTITY_DEFINITIONS;
use crate::session::GeyserSession;
use crate::util::nbt_map::{Compound, NbtMapExt};
use crate::util::with_namespace;

pub struct TrialSpawnerBlockEntityTranslator;

impl BlockEntityTranslator for TrialSpawnerBlockEntityTranslator {
    fn translate_tag(
        &self,
        session: &GeyserSession,
        bedrock: &mut Compound,
        java: Option<&Compound>,
        _: BlockState,
    ) {
        let entity = java
            .and_then(|java| java.compound("spawn_data")?.compound("entity"))
            .filter(|entity| !entity.is_empty());
        let Some(entity) = entity else { return };
        let mut data = Compound::new();
        if let Some(definition) = ENTITY_DEFINITIONS.by_java_identifier(&with_namespace(entity.string("id"))) {
            let identifier = definition.identifier_for(session.protocol_version());
            data.insert("TypeId".into(), Value::String(identifier.into()));
        }
        // Presumably, since these are the only other two extra attributes
        let weight = entity.long_or_none("Size").map_or(1, |size| size as i32);
        data.insert("Weight".into(), Value::Int(weight));
        bedrock.insert("spawn_data".into(), Value::Compound(data));
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::*;

    #[tokio::test]
    async fn the_entity_is_the_one_of_bedrock() {
        for id in ["minecraft:evoker", "evoker"] {
            let java = map([("spawn_data", compound([("entity", compound([("id", string(id))]))]))]);
            let data = [("TypeId", string("minecraft:evocation_illager")), ("Weight", Value::Int(1))];
            let tag = translate("trial_spawner", &[], Some(java)).await;
            assert_eq!(tag, map([("spawn_data", compound(data))]));
        }
        assert_eq!(translate("trial_spawner", &[], Some(map([]))).await, map([]));
    }
}
