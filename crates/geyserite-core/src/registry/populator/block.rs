//! Block registry populator
//!
//! Ported from: org/geysermc/geyser/registry/populator/BlockRegistryPopulator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/BlockRegistryPopulator.java
//!
//! `blocks.nbt` says which block of the newest Bedrock version belongs to every Java block state.
//! Each older version first replaces what is too new for it, then its palette has the runtime ID.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use valence_nbt as vnbt;

use super::conversion::ConversionHelper;
use super::network_nbt::{read_gzip_nbt, to_network_nbt};
use super::{read_resource, PALETTES};
use crate::level::block::{BlockState, JavaBlock};
use crate::level::physics::BoundingBox;
use crate::registry::block::BlockRegistries;
use crate::registry::populator::custom_block_registry_populator::{
    CustomBlockRegistryPopulator, START_OFFSET, Stage as CustomBlockStage,
};
use crate::registry::types::{
    BedrockBlock, BedrockBlockState, BedrockBlockStateValue, BlockMappings,
};
use crate::translator::collision::BlockCollision;
use geyserite_api::block::custom::CustomBlockData;

const DATA_DRIVEN_PALETTES: [&str; 3] = ["26_50", "26_60", "26_70"];

/// If this environment variable is `true`, blocks that a palette lacks are only reported
const ALLOW_MALFORMED_PALETTES: &str = "GEYSER_DEBUG_ALLOW_MALFORMED_PALETTES";

pub struct BlockRegistryPopulator;

impl BlockRegistryPopulator {
    pub fn load_all() {
        CustomBlockRegistryPopulator::populate(CustomBlockStage::Definition);
        Self::register_java_blocks();
        Self::load_collisions();
        CustomBlockRegistryPopulator::populate(CustomBlockStage::NonVanillaRegistration);
        CustomBlockRegistryPopulator::populate(CustomBlockStage::VanillaRegistration);
        CustomBlockRegistryPopulator::populate(CustomBlockStage::CustomRegistration);
        // Like Java, we don't start with a palette that doesn't fit
        if let Err(error) = Self::register_bedrock_blocks() {
            panic!("{error}");
        }
    }

    /// Loads what players collide with
    ///
    /// Ported from: `CollisionRegistryLoader.load`
    fn load_collisions() {
        let collision_data =
            match read_gzip_nbt("resources/mappings/collisions.nbt") {
                Ok(nbt) => nbt,
                Err(error) => {
                    tracing::error!("Failed to load collisions.nbt: {error}");
                    return;
                }
            };
        let (indices, collision_shapes) = match Self::parse_collision_data(&collision_data) {
            Ok(data) => data,
            Err(error) => {
                tracing::error!("Failed to parse collisions.nbt: {error}");
                return;
            }
        };

        let mut collisions = HashMap::new();
        for (java_state_id, collision_index) in indices.into_iter().enumerate() {
            let java_state_id = java_state_id as i32;
            let Some(boxes) = collision_shapes.get(collision_index as usize) else {
                tracing::error!(
                    "Collision index {collision_index} for Java block state {java_state_id} is out of range"
                );
                return;
            };
            let state = BlockState::from_java_id(java_state_id);
            if let Some(collision) = BlockCollision::for_state(state, boxes) {
                collisions.insert(java_state_id, collision);
            }
        }

        let loaded = collisions.len();
        BlockRegistries::collisions().set_data(collisions);
        tracing::info!("Loaded {loaded} Java block collision mappings");
    }

    fn parse_collision_data(
        collision_data: &vnbt::Compound,
    ) -> Result<(Vec<i32>, Vec<Vec<BoundingBox>>), String> {
        let indices = match collision_data.get("indices") {
            Some(vnbt::Value::IntArray(indices)) => indices.clone(),
            _ => return Err("missing indices int array".to_string()),
        };
        let collision_nodes = match collision_data.get("shapes") {
            Some(vnbt::Value::List(vnbt::List::List(nodes))) => nodes,
            _ => return Err("missing shapes list".to_string()),
        };

        let mut collision_shapes = Vec::with_capacity(collision_nodes.len());
        for (collision_index, collision_node) in collision_nodes.iter().enumerate() {
            let box_nodes = match collision_node {
                vnbt::List::List(nodes) => nodes,
                vnbt::List::End if collision_index == 0 => {
                    collision_shapes.push(Vec::new());
                    continue;
                }
                _ => {
                    return Err(format!(
                        "collision {collision_index} is not a list of bounding boxes"
                    ));
                }
            };
            let mut boxes = Vec::with_capacity(box_nodes.len());
            for (box_index, box_node) in box_nodes.iter().enumerate() {
                let values = match box_node {
                    vnbt::List::Double(values) if values.len() == 6 => values,
                    _ => {
                        return Err(format!(
                            "collision {collision_index} box {box_index} does not contain six doubles"
                        ));
                    }
                };
                boxes.push(BoundingBox::new(
                    values[0], values[1], values[2], values[3], values[4], values[5],
                ));
            }
            // Java sorts by the lowest middle Y to keep correction deterministic.
            boxes.sort_by(|left, right| left.middle_y().total_cmp(&right.middle_y()));
            collision_shapes.push(boxes);
        }

        Ok((indices, collision_shapes))
    }

    /// Ported from: `BlockRegistryPopulator.registerJavaBlocks`
    fn register_java_blocks() {
        let state_ids: HashMap<String, i32> = JavaBlock::all()
            .iter()
            .flat_map(JavaBlock::states)
            .map(|state| (state.to_string(), state.java_id()))
            .collect();
        Self::register_interactions(&state_ids);
        let _ = BlockRegistries::java_block_state_identifier_to_id().set(state_ids);
    }

    /// Loads which blocks do something when they are clicked
    ///
    /// Ported from: the end of `BlockRegistryPopulator.registerJavaBlocks`
    fn register_interactions(state_ids: &HashMap<String, i32>) {
        #[derive(serde::Deserialize)]
        struct Interactions {
            always_consumes: Vec<String>,
            requires_may_build: Vec<String>,
        }

        let path = "resources/mappings/interactions.json";
        let interactions: Interactions = match read_resource(path)
            .and_then(|json| serde_json::from_slice(&json).map_err(|error| error.to_string()))
        {
            Ok(interactions) => interactions,
            Err(error) => {
                tracing::error!("Failed to load {path}: {error}");
                return;
            }
        };
        let ids = |states: Vec<String>| {
            states
                .iter()
                .filter_map(|state| {
                    let id = state_ids.get(state);
                    if id.is_none() {
                        tracing::warn!("Unknown block state {state} in {path}");
                    }
                    id.copied()
                })
                .collect()
        };
        let _ = BlockRegistries::interactive().set(ids(interactions.always_consumes));
        let _ = BlockRegistries::interactive_may_build().set(ids(interactions.requires_may_build));
    }

    /// Ported from: `BlockRegistryPopulator.registerBedrockBlocks`
    fn register_bedrock_blocks() -> Result<(), String> {
        let java_blocks = Self::newest_bedrock_states()?;
        let mut shared_states = HashSet::new();
        for (palette, protocol_version) in PALETTES {
            let mappings =
                Self::load_palette(palette, protocol_version, &java_blocks, &mut shared_states)?;
            BlockRegistries::blocks().register(protocol_version, Arc::new(mappings));
        }
        Ok(())
    }

    /// What every Java block state is in the newest Bedrock version
    fn newest_bedrock_states() -> Result<Vec<BedrockBlockState>, String> {
        let mut file = read_gzip_nbt("resources/mappings/blocks.nbt")?;
        let Some(vnbt::Value::List(vnbt::List::Compound(entries))) = file.remove("bedrock_mappings")
        else {
            return Err("blocks.nbt has no mappings".to_string());
        };
        if entries.len() != JavaBlock::total_states() {
            return Err(format!(
                "blocks.nbt has {} block states, but block_states.json has {}",
                entries.len(),
                JavaBlock::total_states()
            ));
        }
        JavaBlock::all()
            .iter()
            .flat_map(|block| block.states().map(move |_| block))
            .zip(entries)
            .map(|(block, entry)| {
                let name = match entry.get("bedrock_identifier") {
                    Some(vnbt::Value::String(name)) => name,
                    _ => block.id(),
                };
                bedrock_state(format!("minecraft:{name}"), entry.get("state"))
            })
            .collect()
    }

    fn load_palette(
        palette: &str,
        protocol_version: i32,
        java_blocks: &[BedrockBlockState],
        shared_states: &mut HashSet<Arc<BedrockBlockState>>,
    ) -> Result<BlockMappings, String> {
        let path = format!("resources/bedrock/block_palette.{palette}.nbt");
        let mut file = read_gzip_nbt(&path)?;
        let Some(vnbt::Value::List(vnbt::List::Compound(mut entries))) = file.remove("blocks") else {
            return Err(format!("{path} has no blocks"));
        };

        let custom_blocks = CustomBlockRegistryPopulator::registered_blocks();
        for block in &custom_blocks {
            entries.extend(CustomBlockRegistryPopulator::custom_block_states(block.as_ref()));
        }
        if !custom_blocks.is_empty() {
            // The client sorts its blocks by the hash of their name
            entries.sort_by_cached_key(|entry| fnv1_64(block_name(entry).unwrap_or_default()));
        }

        let mut bedrock_blocks = Vec::with_capacity(entries.len());
        let mut runtime_ids = HashMap::with_capacity(entries.len());
        for (entry, runtime_id) in entries.iter().zip(0..) {
            let name = block_name(entry).ok_or_else(|| format!("{path} has a block without a name"))?;
            let state = Arc::new(bedrock_state(name.to_string(), entry.get("states"))?);
            let state = shared_states.get(&state).cloned().unwrap_or(state);
            shared_states.insert(state.clone());
            if runtime_ids.insert(state.clone(), runtime_id).is_some() {
                return Err(format!("{path} has the same state twice: {state:?}"));
            }
            bedrock_blocks.push(BedrockBlock { runtime_id, state });
        }

        let custom_identifiers: HashSet<_> = custom_blocks.iter().map(|block| block.identifier()).collect();
        let custom_states: HashMap<_, _> = bedrock_blocks
            .iter()
            .filter(|block| custom_identifiers.contains(block.identifier.as_str()))
            .map(|block| ((block.identifier.clone(), block.properties()), block.runtime_id))
            .collect();

        let helper = ConversionHelper::for_protocol_version(protocol_version);
        let allow_missing =
            std::env::var(ALLOW_MALFORMED_PALETTES).is_ok_and(|value| value.eq_ignore_ascii_case("true"));
        let mut java_to_bedrock = Vec::with_capacity(java_blocks.len());
        let mut missing = HashSet::new();
        for (newest, java_id) in java_blocks.iter().zip(0..) {
            let state = match helper {
                Some(helper) => helper.remap_block(newest.clone()),
                None => newest.clone(),
            };
            let runtime_id = runtime_ids.get(&state).copied().or_else(|| {
                // -1 is a block that tells to update the game
                let java_state = BlockState::from_java_id(java_id);
                if allow_missing && missing.insert(java_state.block().map(JavaBlock::id)) {
                    tracing::error!("{palette} lacks {java_state}, which is {state:?}");
                }
                allow_missing.then_some(-1)
            });
            java_to_bedrock.push(runtime_id.ok_or_else(|| {
                let java_state = BlockState::from_java_id(java_id);
                format!("{path} lacks {java_state}\nOriginal: {newest:?}\nUpdated: {state:?}")
            }));
        }
        for (java_id, state) in CustomBlockRegistryPopulator::vanilla_state_overrides() {
            let key = (state.block().identifier().to_string(), Self::custom_state_properties_string(state.as_ref()));
            java_to_bedrock[java_id as usize] = custom_states
                .get(&key)
                .copied()
                .ok_or_else(|| format!("There is no custom block state {key:?}"));
        }
        let java_to_bedrock: Vec<i32> = java_to_bedrock.into_iter().collect::<Result<_, _>>()?;

        let block_of = |java_state: &str| {
            let state_ids = BlockRegistries::java_block_state_identifier_to_id().get();
            let java_id = state_ids.and_then(|ids| ids.get(java_state)).copied();
            java_id
                .and_then(|java_id| bedrock_blocks.get(java_to_bedrock[java_id as usize] as usize))
                .cloned()
                .ok_or_else(|| format!("{path} lacks {java_state}"))
        };
        Ok(BlockMappings {
            bedrock_air: block_of("minecraft:air")?,
            bedrock_water_id: block_of("minecraft:water[level=0]")?.runtime_id,
            bedrock_moving_block: block_of("minecraft:moving_piston[facing=north,type=normal]")?,
            item_frames: item_frames(&bedrock_blocks),
            custom_block_properties: Self::block_properties(palette, protocol_version, &custom_blocks)?,
            custom_states,
            java_to_bedrock,
            bedrock_blocks,
        })
    }

    /// What the client has to know about blocks that aren't built into it
    fn block_properties(
        palette: &str,
        protocol_version: i32,
        custom_blocks: &[Arc<dyn CustomBlockData>],
    ) -> Result<Vec<(String, Vec<u8>)>, String> {
        let mut properties = Vec::new();
        // Bedrock itself has such blocks since 26.50
        if DATA_DRIVEN_PALETTES.contains(&palette) {
            let path = format!("resources/bedrock/data_driven_blocks.{palette}.nbt");
            for (name, value) in read_gzip_nbt(&path)? {
                let vnbt::Value::Compound(block) = value else {
                    return Err(format!("{path} has no definition of {name}"));
                };
                properties.push((name, to_network_nbt(&block)));
            }
        }
        for (block, id) in custom_blocks.iter().zip(START_OFFSET..) {
            let data = CustomBlockRegistryPopulator::block_property_data(block.as_ref(), id, protocol_version);
            properties.push((block.identifier().to_string(), to_network_nbt(&data)));
        }
        Ok(properties)
    }

    fn custom_state_typed_properties(
        state: &dyn geyserite_api::block::custom::CustomBlockState,
    ) -> Vec<(String, geyserite_api::block::custom::property::PropertyValue)> {
        use geyserite_api::block::custom::property::{PropertyType, PropertyValue};

        let schema = state.block().properties();
        let mut properties: Vec<_> = state
            .properties()
            .into_iter()
            .map(|(name, value_str)| {
                let property_type = schema.get(&name).map(|property| property.property_type());
                let value = match property_type {
                    Some(PropertyType::Boolean) => PropertyValue::Boolean((value_str == "true") as u8),
                    Some(PropertyType::Integer) => PropertyValue::Integer(value_str.parse().unwrap_or(0)),
                    _ => PropertyValue::String(value_str),
                };
                (name, value)
            })
            .collect();
        properties.sort_by(|(left, _), (right, _)| left.cmp(right));
        properties
    }

    pub(super) fn custom_state_properties_string(state: &dyn geyserite_api::block::custom::CustomBlockState) -> String {
        use geyserite_api::block::custom::property::PropertyValue;

        Self::custom_state_typed_properties(state)
            .into_iter()
            .map(|(name, value)| match value {
                PropertyValue::Boolean(value) => format!("{name}={value}"),
                PropertyValue::Integer(value) => format!("{name}={value}"),
                PropertyValue::String(value) => format!("{name}={value}"),
            })
            .collect::<Vec<_>>()
            .join(",")
    }
}

/// The hash by which Bedrock sorts its blocks. Unlike FNV-1a, it multiplies first.
fn fnv1_64(name: &str) -> u64 {
    name.bytes().fold(0xcbf2_9ce4_8422_2325, |hash: u64, byte| {
        hash.wrapping_mul(0x0000_0100_0000_01b3) ^ u64::from(byte)
    })
}

fn block_name(entry: &vnbt::Compound) -> Option<&str> {
    match entry.get("name") {
        Some(vnbt::Value::String(name)) => Some(name),
        _ => None,
    }
}

fn bedrock_state(
    identifier: String,
    states: Option<&vnbt::Value>,
) -> Result<BedrockBlockState, String> {
    let states = match states {
        None => Default::default(),
        Some(vnbt::Value::Compound(states)) => states
            .iter()
            .map(|(name, value)| {
                let value = match value {
                    vnbt::Value::Byte(value) => BedrockBlockStateValue::Byte(*value),
                    vnbt::Value::Int(value) => BedrockBlockStateValue::Int(*value),
                    vnbt::Value::String(value) => BedrockBlockStateValue::String(value.clone()),
                    _ => return Err(format!("{identifier} has an unknown value for {name}")),
                };
                Ok((name.clone(), value))
            })
            .collect::<Result<_, _>>()?,
        Some(_) => return Err(format!("{identifier} has no states")),
    };
    Ok(BedrockBlockState { identifier, states })
}

/// The frames that hold neither a map nor a photo
fn item_frames(blocks: &[BedrockBlock]) -> HashMap<(bool, i32), u32> {
    let off = |block: &BedrockBlock, state: &str| {
        matches!(block.states.get(state), Some(BedrockBlockStateValue::Byte(0)))
    };
    let mut frames = HashMap::new();
    for block in blocks {
        let glow = match block.identifier.as_str() {
            "minecraft:frame" => false,
            "minecraft:glow_frame" => true,
            _ => continue,
        };
        if !off(block, "item_frame_map_bit") || !off(block, "item_frame_photo_bit") {
            continue;
        }
        if let Some(BedrockBlockStateValue::Int(facing)) = block.states.get("facing_direction") {
            frames.insert((glow, *facing), block.runtime_id as u32);
        }
    }
    frames
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::block::java_block::state;
    use crate::registry::custom_types::CustomSkull;
    use crate::registry::{Registries, DEFAULT_BEDROCK_PROTOCOL};

    fn blocks(protocol_version: i32) -> Arc<BlockMappings> {
        Registries::load();
        BlockRegistries::blocks().get(protocol_version).unwrap()
    }

    #[test]
    fn the_palette_has_every_state_of_a_custom_skull() {
        let skull = CustomSkull::new("abc").unwrap();
        let states: Vec<_> = CustomBlockRegistryPopulator::custom_block_states(skull.block.as_ref())
            .iter()
            .map(|entry| bedrock_state(String::new(), entry.get("states")).unwrap().properties())
            .collect();
        assert_eq!(states.len(), 21);
        let floor = (0..16).map(|rotation| skull.floor_state(rotation));
        let walls = [0, 90, 180, 270].map(|degrees| skull.wall_state(degrees));
        for state in floor.chain(walls) {
            assert!(states.contains(&state), "{state} is not in {states:?}");
        }
    }

    #[test]
    fn collisions_know_that_chests_are_taller_in_bedrock() {
        Registries::load();
        let push_up = |block| {
            BlockRegistries::get_collision(state(block, &[]).java_id()).unwrap().push_up_for_teleport()
        };
        assert_eq!(push_up("chest"), 0.075);
        assert_eq!(push_up("trapped_chest"), 0.0);
    }

    #[test]
    fn every_direction_has_its_item_frame() {
        use geyserite_protocol_java::packets::clientbound::Direction;

        let blocks = blocks(DEFAULT_BEDROCK_PROTOCOL);
        let mut found = HashSet::new();
        for glow in [false, true] {
            for facing in (0..6).map(Direction::from_id) {
                let id = blocks.item_frame(glow, facing).unwrap();
                let block = &blocks.bedrock_blocks[id as usize];
                assert_eq!(block.identifier == "minecraft:glow_frame", glow);
                assert!(found.insert(id));
            }
        }
    }

    #[test]
    fn every_version_has_a_block_for_every_java_state() {
        for (palette, protocol_version) in PALETTES {
            let blocks = blocks(protocol_version);
            assert_eq!(blocks.java_to_bedrock.len(), JavaBlock::total_states(), "{palette}");
            for (id, block) in blocks.bedrock_blocks.iter().enumerate() {
                assert_eq!(block.runtime_id, id as i32);
            }
            let without_block = JavaBlock::all()
                .iter()
                .filter(|block| !block.id().ends_with("air"))
                .flat_map(JavaBlock::states)
                .find(|state| blocks.get_bedrock_block_id(state.java_id()) == blocks.bedrock_air.runtime_id);
            assert_eq!(without_block.map(|state| state.to_string()), None, "{palette}");
            assert_eq!(blocks.bedrock_moving_block.identifier, "minecraft:moving_block");
            let water = &blocks.bedrock_blocks[blocks.bedrock_water_id as usize];
            assert_eq!((water.identifier.as_str(), water.properties().as_str()), ("minecraft:water", "liquid_depth=0"));
        }
    }

    #[test]
    fn versions_in_between_use_the_palette_below() {
        assert!(Arc::ptr_eq(&blocks(2168), &blocks(2169)));
        assert!(Arc::ptr_eq(&blocks(2259), &blocks(2300)));
        assert!(!Arc::ptr_eq(&blocks(2168), &blocks(2193)));
        assert!(BlockRegistries::blocks().get(923).is_none());
    }

    #[test]
    fn older_versions_show_a_fallback() {
        let name = |protocol_version, block| {
            blocks(protocol_version).get_bedrock_block(state(block, &[]).java_id()).identifier.clone()
        };
        assert_eq!(name(2259, "snow_bricks"), "minecraft:snow_bricks");
        assert_eq!(name(2225, "snow_bricks"), "minecraft:quartz_bricks");
        assert_eq!(name(2193, "ice_crystal"), "minecraft:small_amethyst_bud");
        assert_eq!(name(2168, "red_wool_stairs"), "minecraft:crimson_stairs");
        assert_eq!(name(1001, "cinnabar"), "minecraft:cinnabar");
        assert_eq!(name(975, "cinnabar"), "minecraft:red_concrete");
        assert_eq!(name(944, "golden_dandelion"), "minecraft:golden_dandelion");
        assert_eq!(name(924, "golden_dandelion"), "minecraft:dandelion");
    }

    #[test]
    fn clients_learn_about_the_data_driven_blocks_of_bedrock() {
        assert_eq!(blocks(2168).custom_block_properties.len(), 0);
        assert_eq!(blocks(2193).custom_block_properties.len(), 98);
        assert_eq!(blocks(2225).custom_block_properties.len(), 98);
        let newest = blocks(2259);
        assert_eq!(newest.custom_block_properties.len(), 125);
        for (name, nbt) in &newest.custom_block_properties {
            assert!(name.starts_with("minecraft:"), "{name}");
            assert_eq!(nbt[..2], [10, 0]);
        }
    }
}
