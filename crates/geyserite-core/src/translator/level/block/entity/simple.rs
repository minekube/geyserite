//! Block entities with only a value or two
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/BeaconBlockEntityTranslator.java
//! Ported from: org/geysermc/geyser/translator/level/block/entity/CopperBlockEntityTranslator.java
//! Ported from: org/geysermc/geyser/translator/level/block/entity/DecoratedPotBlockEntityTranslator.java
//! Ported from: org/geysermc/geyser/translator/level/block/entity/ShulkerBoxBlockEntityTranslator.java

use nbtx::Value;

use super::BlockEntityTranslator;
use crate::level::block::types::BlockState;
use crate::session::GeyserSession;
use crate::util::nbt_map::{Compound, NbtMapExt};

pub struct BeaconBlockEntityTranslator;

impl BlockEntityTranslator for BeaconBlockEntityTranslator {
    fn translate_tag(
        &self,
        _: &GeyserSession,
        bedrock: &mut Compound,
        java: Option<&Compound>,
        _: BlockState,
    ) {
        let Some(java) = java else { return };
        for key in ["primary", "secondary"] {
            // The effects here generally map one-to-one Java <-> Bedrock. Only the newer ones get
            // more complicated
            let effect = java.int(key);
            bedrock.insert(key.into(), Value::Int(if effect == -1 { 0 } else { effect }));
        }
    }
}

/// The statue of a copper golem
pub struct CopperBlockEntityTranslator;

impl BlockEntityTranslator for CopperBlockEntityTranslator {
    fn translate_tag(
        &self,
        _: &GeyserSession,
        bedrock: &mut Compound,
        _: Option<&Compound>,
        state: BlockState,
    ) {
        // Copper golem poses are set through block states on Java and through NBT on bedrock
        let pose = match state.value("copper_golem_pose") {
            Some("sitting") => 1,
            Some("running") => 2,
            Some("star") => 3,
            _ => 0,
        };
        bedrock.insert("isMovable".into(), Value::Byte(0));
        bedrock.insert("Pose".into(), Value::Int(pose));
    }

    fn requires_block_state(&self) -> bool {
        true
    }
}

pub struct DecoratedPotBlockEntityTranslator;

impl BlockEntityTranslator for DecoratedPotBlockEntityTranslator {
    fn translate_tag(
        &self,
        _: &GeyserSession,
        bedrock: &mut Compound,
        java: Option<&Compound>,
        _: BlockState,
    ) {
        // exact same format
        let Some(java) = java else { return };
        bedrock.insert("sherds".into(), Value::List(java.list("sherds").to_vec()));
    }
}

pub struct ShulkerBoxBlockEntityTranslator;

impl BlockEntityTranslator for ShulkerBoxBlockEntityTranslator {
    fn translate_tag(
        &self,
        _: &GeyserSession,
        bedrock: &mut Compound,
        _: Option<&Compound>,
        state: BlockState,
    ) {
        if let Some(facing) = state.facing() {
            bedrock.insert("facing".into(), Value::Byte(facing as i8));
        }
    }

    fn requires_block_state(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::*;

    #[tokio::test]
    async fn a_beacon_without_effects_has_zeros() {
        let java = map([("primary", Value::Int(-1)), ("secondary", Value::Int(10))]);
        let expected = map([("primary", Value::Int(0)), ("secondary", Value::Int(10))]);
        assert_eq!(translate("beacon", &[], Some(java)).await, expected);
        assert_eq!(translate("beacon", &[], None).await, map([]));
    }

    #[tokio::test]
    async fn a_statue_has_its_pose() {
        let pose = [("copper_golem_pose", "star")];
        let tag = translate("waxed_exposed_copper_golem_statue", &pose, None).await;
        assert_eq!(tag, map([("isMovable", Value::Byte(0)), ("Pose", Value::Int(3))]));
    }

    #[tokio::test]
    async fn a_pot_keeps_its_sherds() {
        let sherds = Value::List(vec![string("minecraft:brick"), string("minecraft:skull_pottery_sherd")]);
        let java = map([("sherds", sherds)]);
        assert_eq!(translate("decorated_pot", &[], Some(java.clone())).await, java);
    }

    #[tokio::test]
    async fn a_shulker_box_faces_somewhere() {
        let tag = translate("red_shulker_box", &[("facing", "east")], None).await;
        assert_eq!(tag, map([("facing", Value::Byte(5))]));
    }
}
