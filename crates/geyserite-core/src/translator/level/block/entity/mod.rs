//! What Bedrock needs to know about a block on top of its state
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/BlockEntityTranslator.java
//! Ported from: org/geysermc/geyser/translator/level/block/entity/RequiresBlockState.java
//! Ported from: org/geysermc/geyser/translator/level/block/entity/EmptyBlockEntityTranslator.java
//! Ported from: org/geysermc/geyser/registry/loader/BlockEntityRegistryLoader.java
//! Ported from: org/geysermc/geyser/util/BlockEntityUtils.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity

mod banner;
mod bedrock_only;
mod brushable;
mod campfire;
mod command_block;
mod decorated_pot;
mod double_chest;
mod end_gateway;
mod jigsaw;
pub mod piston;
mod shelf;
mod sign;
mod simple;
mod skull;
mod spawner;
mod structure_block;
mod trial_spawner;
mod vault;

use nbtx::Value;

pub use geyserite_protocol_java::data::BlockEntityType;

pub use bedrock_only::{bedrock_only_tag, has_bedrock_only_tag, piston_tag};
pub(crate) use bedrock_only::block_state_nbt;
pub use decorated_pot::{pot_decorations, read_decorated_pot_pattern};
pub(crate) use double_chest::pair_position;
pub use sign::SignBlockEntityTranslator;
#[cfg(test)]
pub(crate) use skull::log_invalid_skull;
pub use skull::translate_skull;
pub(crate) use structure_block::{bedrock_mirror, bedrock_rotation};

use crate::level::block::BlockState;
use crate::session::GeyserSession;
use crate::translator::text_budget::TextBudget;
use crate::util::nbt_map::Compound;
use crate::util::{HANGING_SIGN_WIDTH_MAX, SIGN_WIDTH_MAX};

pub type Position = (i32, i32, i32);

pub trait BlockEntityTranslator: Send + Sync {
    /// Adds what is special about the block to its tag. The NBT is only missing if the block state
    /// is required.
    fn translate_tag(
        &self,
        session: &GeyserSession,
        bedrock: &mut Compound,
        java: Option<&Compound>,
        state: BlockState,
    );

    /// Whether the tag depends on the block state, so that it's needed even without NBT
    fn requires_block_state(&self) -> bool {
        false
    }

    /// The whole tag of the block
    fn block_entity_tag(
        &self,
        session: &GeyserSession,
        block_entity_type: BlockEntityType,
        position: Position,
        java: Option<&Compound>,
        state: BlockState,
    ) -> Compound {
        let mut tag = constant_tag(&bedrock_id(block_entity_type), position);
        if java.is_some() || self.requires_block_state() {
            self.translate_tag(session, &mut tag, java, state);
        }
        tag
    }
}

/// What every tag has
///
/// Ported from: `BlockEntityTranslator.getConstantBedrockTag`
pub fn constant_tag(bedrock_id: &str, (x, y, z): Position) -> Compound {
    Compound::from([
        ("x".into(), Value::Int(x)),
        ("y".into(), Value::Int(y)),
        ("z".into(), Value::Int(z)),
        ("id".into(), Value::String(bedrock_id.into())),
    ])
}

/// Ported from: `BlockEntityUtils.getBedrockBlockEntityId`
pub fn bedrock_id(block_entity_type: BlockEntityType) -> String {
    match block_entity_type {
        BlockEntityType::EnchantingTable => "EnchantTable".into(),
        BlockEntityType::Jigsaw => "JigsawBlock".into(),
        BlockEntityType::Piston => "PistonArm".into(),
        BlockEntityType::PotentSulfur => "PotentSulfurBlock".into(),
        BlockEntityType::TrappedChest => "Chest".into(),
        _ => block_entity_type.name(),
    }
}

/// Most blocks have nothing special, for them Java has an empty translator too
struct EmptyBlockEntityTranslator;

impl BlockEntityTranslator for EmptyBlockEntityTranslator {
    /// Empty in Java too
    fn translate_tag(
        &self,
        _: &GeyserSession,
        _: &mut Compound,
        _: Option<&Compound>,
        _: BlockState,
    ) {
    }
}

fn translator(block_entity_type: BlockEntityType) -> &'static dyn BlockEntityTranslator {
    match block_entity_type {
        BlockEntityType::Banner => &banner::BannerBlockEntityTranslator,
        BlockEntityType::Beacon => &simple::BeaconBlockEntityTranslator,
        BlockEntityType::BrushableBlock => &brushable::BrushableBlockEntityTranslator,
        BlockEntityType::Campfire => &campfire::CampfireBlockEntityTranslator,
        BlockEntityType::Chest | BlockEntityType::TrappedChest => {
            &double_chest::DoubleChestBlockEntityTranslator
        }
        BlockEntityType::CommandBlock => &command_block::CommandBlockBlockEntityTranslator,
        BlockEntityType::CopperGolemStatue => &simple::CopperBlockEntityTranslator,
        BlockEntityType::DecoratedPot => &decorated_pot::DecoratedPotBlockEntityTranslator,
        BlockEntityType::EndGateway => &end_gateway::EndGatewayBlockEntityTranslator,
        BlockEntityType::HangingSign => {
            &SignBlockEntityTranslator { width_max: HANGING_SIGN_WIDTH_MAX }
        }
        BlockEntityType::Jigsaw => &jigsaw::JigsawBlockBlockEntityTranslator,
        BlockEntityType::MobSpawner => &spawner::SpawnerBlockEntityTranslator,
        BlockEntityType::Shelf => &shelf::ShelfBlockEntityTranslator,
        BlockEntityType::ShulkerBox => &simple::ShulkerBoxBlockEntityTranslator,
        BlockEntityType::Sign => &SignBlockEntityTranslator { width_max: SIGN_WIDTH_MAX },
        BlockEntityType::Skull => &skull::SkullBlockEntityTranslator,
        BlockEntityType::StructureBlock => &structure_block::StructureBlockBlockEntityTranslator,
        BlockEntityType::TrialSpawner => &trial_spawner::TrialSpawnerBlockEntityTranslator,
        BlockEntityType::Vault => &vault::VaultBlockEntityTranslator,
        _ => &EmptyBlockEntityTranslator,
    }
}

/// The Bedrock tag of a block entity, or `None` if the block isn't one of that type
pub fn block_entity_tag(
    session: &GeyserSession,
    block_entity_type: BlockEntityType,
    position: Position,
    java: Option<&Compound>,
    state: BlockState,
) -> Option<Compound> {
    if state.block()?.block_entity_type() != Some(block_entity_type) {
        return None;
    }
    let translator = translator(block_entity_type);
    Some(TextBudget::ITEM.run(|| translator.block_entity_tag(session, block_entity_type, position, java, state)))
}

/// Puts the block into the chunk cache, together with an empty chunk around it
#[cfg(test)]
pub(crate) fn update_test_chunk(session: &GeyserSession, state: BlockState, (x, y, z): Position) {
    let mut cache = session.chunk_cache().write();
    cache.add_empty_chunk(x >> 4, z >> 4);
    cache.update_block(x, y, z, state.java_id());
}

#[cfg(test)]
pub(super) mod test_util {
    use super::*;
    use crate::level::block::java_block::state;

    pub fn string(value: &str) -> Value {
        Value::String(value.into())
    }

    pub fn map<const N: usize>(entries: [(&str, Value); N]) -> Compound {
        entries.into_iter().map(|(key, value)| (key.to_string(), value)).collect()
    }

    pub fn compound<const N: usize>(entries: [(&str, Value); N]) -> Value {
        Value::Compound(map(entries))
    }

    /// The tag without its position and id
    pub async fn translate(
        block: &str,
        properties: &[(&str, &str)],
        java: Option<Compound>,
    ) -> Compound {
        let session = GeyserSession::for_test().await;
        translate_with(&session, block, properties, java)
    }

    pub fn translate_with(
        session: &GeyserSession,
        block: &str,
        properties: &[(&str, &str)],
        java: Option<Compound>,
    ) -> Compound {
        let state = state(block, properties);
        let block_entity_type = state.block().unwrap().block_entity_type().unwrap();
        let mut tag =
            block_entity_tag(session, block_entity_type, (1, 2, 3), java.as_ref(), state).unwrap();
        for key in ["x", "y", "z", "id"] {
            tag.remove(key);
        }
        tag
    }
}

#[cfg(test)]
mod tests {
    use super::test_util::*;
    use super::*;
    use crate::level::block::java_block::state;

    #[tokio::test]
    async fn a_block_entity_without_specialties_has_its_position_and_id() {
        let session = GeyserSession::for_test().await;
        let table = state("enchanting_table", &[]);
        let tag =
            block_entity_tag(&session, BlockEntityType::EnchantingTable, (1, -2, 3), None, table);
        let expected = map([
            ("x", Value::Int(1)),
            ("y", Value::Int(-2)),
            ("z", Value::Int(3)),
            ("id", string("EnchantTable")),
        ]);
        assert_eq!(tag, Some(expected));
    }

    #[tokio::test]
    async fn the_block_has_to_be_of_that_type() {
        let session = GeyserSession::for_test().await;
        let stone = state("stone", &[]);
        let tag = block_entity_tag(&session, BlockEntityType::Beacon, (0, 0, 0), None, stone);
        assert_eq!(tag, None);
    }

    #[test]
    fn ids_are_the_ones_of_bedrock() {
        assert_eq!(bedrock_id(BlockEntityType::TrappedChest), "Chest");
        assert_eq!(bedrock_id(BlockEntityType::BrewingStand), "BrewingStand");
        assert_eq!(bedrock_id(BlockEntityType::PotentSulfur), "PotentSulfurBlock");
    }
}
