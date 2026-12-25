//! Blocks which are only block entities in Bedrock
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/BedrockChunkWantsBlockEntityTag.java
//! Ported from: org/geysermc/geyser/level/block/type/BedBlock.java
//! Ported from: org/geysermc/geyser/level/block/type/CauldronBlock.java
//! Ported from: org/geysermc/geyser/level/block/type/FlowerPotBlock.java
//! Ported from: org/geysermc/geyser/level/block/type/LecternBlock.java
//! Ported from: org/geysermc/geyser/level/block/type/PistonBlock.java

use nbtx::Value;

use super::{constant_tag, Position};
use crate::level::block::java_block::{BlockClass, JavaBlock};
use crate::level::block::types::BlockState;
use crate::registry::{BedrockBlock, BedrockBlockStateValue, BlockMappings};
use crate::translator::inventory::lectern::get_base_lectern_tag;
use crate::util::nbt_map::Compound;

/// Whether [`bedrock_only_tag`] gives a tag
pub fn has_bedrock_only_tag(state: BlockState) -> bool {
    state.block().is_some_and(|block| {
        matches!(
            block.class(),
            BlockClass::BedBlock
                | BlockClass::CauldronBlock
                | BlockClass::FlowerPotBlock
                | BlockClass::LecternBlock
                | BlockClass::PistonBlock
        )
    })
}

/// The tag which is needed when a chunk is loaded and when the block changes
pub fn bedrock_only_tag(
    mappings: &BlockMappings,
    state: BlockState,
    position: Position,
) -> Option<Compound> {
    let block = state.block()?;
    match block.class() {
        BlockClass::BedBlock => {
            let mut tag = constant_tag("Bed", position);
            tag.insert("color".into(), Value::Byte(block.dye_color()? as i8));
            Some(tag)
        }
        // This is required to make rendering not look weird on chunk load (lava and snow cauldrons
        // look dim)
        BlockClass::CauldronBlock => {
            let mut tag = constant_tag("Cauldron", position);
            tag.insert("isMovable".into(), Value::Byte(0));
            tag.insert("PotionId".into(), Value::Short(-1));
            tag.insert("PotionType".into(), Value::Short(-1));
            tag.insert("Items".into(), Value::List(Vec::new()));
            Some(tag)
        }
        BlockClass::FlowerPotBlock => {
            let mut tag = constant_tag("FlowerPot", position);
            tag.insert("isMovable".into(), Value::Byte(1));
            if let Some(plant) = block.flower().filter(|flower| *flower != "air") {
                // It has to be the last state, mangrove propagules break otherwise
                let plant = JavaBlock::by_identifier(plant)?.states().last()?;
                let plant = block_state_nbt(mappings.get_bedrock_block(plant.java_id()));
                tag.insert("PlantBlock".into(), Value::Compound(plant));
            }
            Some(tag)
        }
        BlockClass::LecternBlock => {
            match get_base_lectern_tag(position, state.is_true("has_book")) {
                Value::Compound(tag) => Some(tag),
                _ => None,
            }
        }
        BlockClass::PistonBlock => {
            let extended = state.is_true("extended");
            let progress = if extended { 1.0 } else { 0.0 };
            let piston_state = if extended { 2 } else { 0 };
            let sticky = block.id() == "sticky_piston";
            Some(piston_tag(position, progress, progress, piston_state, sticky))
        }
        _ => None,
    }
}

/// Ported from: `PistonBlockEntity.buildStaticPistonTag`
pub fn piston_tag(
    position: Position,
    progress: f32,
    last_progress: f32,
    state: i8,
    sticky: bool,
) -> Compound {
    let mut tag = constant_tag("PistonArm", position);
    tag.insert("Progress".into(), Value::Float(progress));
    tag.insert("LastProgress".into(), Value::Float(last_progress));
    tag.insert("NewState".into(), Value::Byte(state));
    tag.insert("State".into(), Value::Byte(state));
    tag.insert("Sticky".into(), Value::Byte(sticky.into()));
    tag.insert("isMovable".into(), Value::Byte(0));
    tag
}

/// How the palette of Bedrock has the block
pub(crate) fn block_state_nbt(block: &BedrockBlock) -> Compound {
    let states = block.states.iter().map(|(name, value)| {
        let value = match value {
            BedrockBlockStateValue::Byte(value) => Value::Byte(*value),
            BedrockBlockStateValue::Short(value) => Value::Short(*value),
            BedrockBlockStateValue::Int(value) => Value::Int(*value),
            BedrockBlockStateValue::Long(value) => Value::Long(*value),
            BedrockBlockStateValue::String(value) => Value::String(value.clone()),
        };
        (name.clone(), value)
    });
    Compound::from([
        ("name".into(), Value::String(block.identifier.to_string())),
        ("states".into(), Value::Compound(states.collect())),
    ])
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::*;
    use crate::level::block::java_block::state;

    fn tag(state: BlockState) -> Option<Compound> {
        let mut java_to_bedrock = vec![0; 40_000];
        let propagule = JavaBlock::by_identifier("mangrove_propagule").unwrap().states().last();
        java_to_bedrock[propagule.unwrap().java_id() as usize] = 1;
        let propagule = BedrockBlock {
            runtime_id: 1,
            identifier: "minecraft:mangrove_propagule".into(),
            states: [("hanging".to_string(), BedrockBlockStateValue::Byte(0))].into(),
        };
        let bedrock_blocks = vec![BedrockBlock::default(), propagule];
        let mappings = BlockMappings { java_to_bedrock, bedrock_blocks, ..Default::default() };
        let tag = bedrock_only_tag(&mappings, state, (1, 2, 3));
        assert_eq!(tag.is_some(), has_bedrock_only_tag(state));
        tag.map(|mut tag| {
            for key in ["x", "y", "z"] {
                tag.remove(key);
            }
            tag
        })
    }

    #[test]
    fn beds_have_their_color() {
        let expected = map([("id", string("Bed")), ("color", Value::Byte(3))]);
        assert_eq!(tag(state("light_blue_bed", &[("part", "head")])), Some(expected));
        assert_eq!(tag(state("light_blue_wool", &[])), None);
    }

    #[test]
    fn all_kinds_of_cauldrons_are_cauldrons() {
        for cauldron in ["cauldron", "water_cauldron", "lava_cauldron", "powder_snow_cauldron"] {
            assert_eq!(tag(state(cauldron, &[])).unwrap()["id"], string("Cauldron"));
        }
    }

    #[test]
    fn a_flower_pot_has_its_plant() {
        let empty = map([("id", string("FlowerPot")), ("isMovable", Value::Byte(1))]);
        assert_eq!(tag(state("flower_pot", &[])), Some(empty.clone()));
        let plant = tag(state("potted_mangrove_propagule", &[])).unwrap();
        let expected = compound([
            ("name", string("minecraft:mangrove_propagule")),
            ("states", compound([("hanging", Value::Byte(0))])),
        ]);
        assert_eq!(plant["PlantBlock"], expected);
    }

    #[test]
    fn a_piston_is_extended_or_not() {
        let extended = tag(state("sticky_piston", &[("extended", "true")])).unwrap();
        assert_eq!(extended["Progress"], Value::Float(1.0));
        assert_eq!(extended["State"], Value::Byte(2));
        assert_eq!(extended["Sticky"], Value::Byte(1));
        let retracted = tag(state("piston", &[("extended", "false")])).unwrap();
        assert_eq!(retracted["LastProgress"], Value::Float(0.0));
        assert_eq!(retracted["NewState"], Value::Byte(0));
        assert_eq!(retracted["Sticky"], Value::Byte(0));
    }

    #[test]
    fn a_lectern_may_have_a_book() {
        assert!(tag(state("lectern", &[("has_book", "true")])).unwrap().contains_key("book"));
        assert!(!tag(state("lectern", &[("has_book", "false")])).unwrap().contains_key("book"));
    }
}
