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
use super::network_nbt::{read_gzip_nbt, read_gzip_nbt_list, to_network_nbt};
use super::{read_resource, PALETTES};
use crate::level::block::{BlockState, JavaBlock};
use crate::level::physics::BoundingBox;
use crate::registry::block::BlockRegistries;
use crate::registry::populator::custom_block_registry_populator::{
    CustomBlockRegistryPopulator, START_OFFSET, Stage as CustomBlockStage,
};
use crate::registry::types::{
    BedrockBlock, BedrockBlockState, BedrockBlockStateValue, BedrockBlockStates, BlockMappings,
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
        Self::load_collisions();
        Self::load_shapes();
        Self::register_interactions();
        CustomBlockRegistryPopulator::populate(CustomBlockStage::NonVanillaRegistration);
        CustomBlockRegistryPopulator::populate(CustomBlockStage::VanillaRegistration);
        CustomBlockRegistryPopulator::populate(CustomBlockStage::CustomRegistration);
        // Like Java, we don't start with a palette that doesn't fit
        if let Err(error) = Self::register_bedrock_blocks() {
            panic!("{error}");
        }
    }

    /// The boxes every block state has in a file of the mappings, and at which place in it they are
    fn load_boxes(name: &str) -> Result<Vec<(i32, Arc<[BoundingBox]>)>, String> {
        let file = read_gzip_nbt(&format!("resources/mappings/{name}"))?;
        let (indices, shapes) = Self::parse_shapes(&file)?;
        indices
            .into_iter()
            .map(|index| match shapes.get(index as usize) {
                Some(boxes) => Ok((index, boxes.clone())),
                None => Err(format!("there is no shape {index}")),
            })
            .collect()
    }

    /// Ported from: org/geysermc/geyser/registry/loader/CollisionRegistryLoader.java
    fn load_collisions() {
        let states = match Self::load_boxes("collisions.nbt") {
            Ok(states) => states,
            Err(error) => return tracing::error!("Failed to load collisions.nbt: {error}"),
        };
        let collisions: HashMap<_, _> = (0..)
            .zip(&states)
            .filter_map(|(java_id, (index, boxes))| {
                // The mappings put the full block there
                let is_solid = *index == 1;
                let state = BlockState::from_java_id(java_id);
                Some((java_id, BlockCollision::for_state(state, boxes, is_solid)?))
            })
            .collect();
        tracing::debug!("Loaded {} Java block collision mappings", collisions.len());
        BlockRegistries::collisions().set_data(collisions);
    }

    /// Ported from: org/geysermc/geyser/registry/loader/BlockShapeRegistryLoader.java
    fn load_shapes() {
        match Self::load_boxes("block_shapes.nbt") {
            Ok(states) => {
                let shapes = states.into_iter().map(|(_, boxes)| boxes).collect();
                let _ = BlockRegistries::shapes().set(shapes);
            }
            Err(error) => tracing::error!("Failed to load block_shapes.nbt: {error}"),
        }
    }

    fn parse_shapes(file: &vnbt::Compound) -> Result<(Vec<i32>, Vec<Arc<[BoundingBox]>>), String> {
        let Some(vnbt::Value::IntArray(indices)) = file.get("indices") else {
            return Err("missing indices int array".to_string());
        };
        let Some(vnbt::Value::List(vnbt::List::List(shapes))) = file.get("shapes") else {
            return Err("missing shapes list".to_string());
        };
        let parse_box = |values: &vnbt::List| match values {
            vnbt::List::Double(values) => match values[..] {
                [x, y, z, width, height, depth] => {
                    Some(BoundingBox::new(x, y, z, width, height, depth))
                }
                _ => None,
            },
            _ => None,
        };
        let shapes = shapes.iter().enumerate().map(|(index, shape)| {
            let boxes: Option<Vec<_>> = match shape {
                vnbt::List::List(boxes) => boxes.iter().map(parse_box).collect(),
                // Blocks without a box have a list without a type
                vnbt::List::End => Some(Vec::new()),
                _ => None,
            };
            let mut boxes = boxes.ok_or_else(|| format!("shape {index} is not a list of boxes"))?;
            // Java sorts by the lowest middle Y to keep correction deterministic.
            boxes.sort_by(|left, right| left.middle_y().total_cmp(&right.middle_y()));
            Ok(boxes.into())
        });
        Ok((indices.clone(), shapes.collect::<Result<_, String>>()?))
    }

    /// Loads which blocks do something when they are clicked
    ///
    /// Ported from: the end of `BlockRegistryPopulator.registerJavaBlocks`
    fn register_interactions() {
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
                    let known = BlockState::by_identifier(state);
                    if known.is_none() {
                        tracing::warn!("Unknown block state {state} in {path}");
                    }
                    known.map(|state| state.java_id())
                })
                .collect()
        };
        let _ = BlockRegistries::interactive().set(ids(interactions.always_consumes));
        let _ = BlockRegistries::interactive_may_build().set(ids(interactions.requires_may_build));
    }

    /// Ported from: `BlockRegistryPopulator.registerBedrockBlocks`
    fn register_bedrock_blocks() -> Result<(), String> {
        let mut shared = SharedTexts::default();
        let java_blocks = Self::newest_bedrock_states(&mut shared)?;
        for (palette, protocol_version) in PALETTES {
            let mappings =
                Self::load_palette(palette, protocol_version, &java_blocks, &mut shared)?;
            BlockRegistries::blocks().register(protocol_version, Arc::new(mappings));
        }
        Ok(())
    }

    /// What every Java block state is in the newest Bedrock version
    fn newest_bedrock_states(shared: &mut SharedTexts) -> Result<Vec<SharedState>, String> {
        let expected = JavaBlock::vanilla_states();
        let mut blocks =
            JavaBlock::all().iter().flat_map(|block| block.states().map(move |_| block)).take(expected);
        let states = read_gzip_nbt_list("resources/mappings/blocks.nbt", "bedrock_mappings", |entry| {
            let block = blocks
                .next()
                .ok_or_else(|| format!("blocks.nbt has more than the {expected} states of block_states.json"))?;
            let name = match entry.get("bedrock_identifier") {
                Some(vnbt::Value::String(name)) => name,
                _ => block.id(),
            };
            Ok(shared.state(bedrock_state(format!("minecraft:{name}"), entry.get("state"))?))
        })?;
        if states.len() != expected {
            return Err(format!(
                "blocks.nbt has {} block states, but block_states.json has {expected}",
                states.len()
            ));
        }
        Ok(states)
    }

    fn load_palette(
        palette: &str,
        protocol_version: i32,
        java_blocks: &[SharedState],
        shared: &mut SharedTexts,
    ) -> Result<BlockMappings, String> {
        let path = format!("resources/bedrock/block_palette.{palette}.nbt");
        let mut read = |entry: vnbt::Compound| {
            let Some(vnbt::Value::String(name)) = entry.get("name") else {
                return Err(format!("{path} has a block without a name"));
            };
            Ok(shared.state(bedrock_state(name.clone(), entry.get("states"))?))
        };
        let mut states = read_gzip_nbt_list(&path, "blocks", &mut read)?;

        let custom_blocks = CustomBlockRegistryPopulator::registered_blocks();
        for block in &custom_blocks {
            for entry in CustomBlockRegistryPopulator::custom_block_states(block.as_ref()) {
                states.push(read(entry)?);
            }
        }
        if !custom_blocks.is_empty() {
            // The client sorts its blocks by the hash of their name
            states.sort_by_cached_key(|(identifier, _)| fnv1_64(identifier));
        }

        let bedrock_blocks: Vec<_> = states
            .into_iter()
            .zip(0..)
            .map(|((identifier, states), runtime_id)| BedrockBlock { runtime_id, identifier, states })
            .collect();
        let mut runtime_ids = HashMap::with_capacity(bedrock_blocks.len());
        for BedrockBlock { runtime_id, identifier, states } in &bedrock_blocks {
            if let Some(first) = runtime_ids.insert((&**identifier, &**states), *runtime_id) {
                return Err(format!("{path} has the state of {first} again as {runtime_id}"));
            }
        }

        let custom_identifiers: HashSet<_> = custom_blocks.iter().map(|block| block.identifier()).collect();
        let custom_states: HashMap<_, _> = bedrock_blocks
            .iter()
            .filter(|block| custom_identifiers.contains(&*block.identifier))
            .map(|block| ((block.identifier.to_string(), block.properties()), block.runtime_id))
            .collect();

        let helper = ConversionHelper::for_protocol_version(protocol_version);
        let allow_missing =
            std::env::var(ALLOW_MALFORMED_PALETTES).is_ok_and(|value| value.eq_ignore_ascii_case("true"));
        let mut java_to_bedrock = Vec::with_capacity(java_blocks.len());
        let mut missing = HashSet::new();
        for (newest, java_id) in java_blocks.iter().zip(0..) {
            let (identifier, states) = newest;
            let mut state = BedrockBlockState {
                identifier: identifier.to_string(),
                states: states.iter().cloned().collect(),
            };
            if let Some(helper) = helper {
                state = helper.remap_block(state);
            }
            // In the order of the shared ones, by name
            let state = (state.identifier, state.states.into_iter().collect::<Vec<_>>());
            let runtime_id = runtime_ids.get(&(&*state.0, &*state.1)).copied().or_else(|| {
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
        let mut replaced_vanilla_ids = HashMap::new();
        for (java_id, state) in CustomBlockRegistryPopulator::vanilla_state_overrides() {
            let key = (state.block().identifier().to_string(), Self::custom_state_properties_string(state.as_ref()));
            let custom = custom_states
                .get(&key)
                .copied()
                .ok_or_else(|| format!("There is no custom block state {key:?}"));
            if let Ok(vanilla) = std::mem::replace(&mut java_to_bedrock[java_id as usize], custom) {
                replaced_vanilla_ids.insert(java_id, vanilla);
            }
        }
        let mut java_to_bedrock: Vec<i32> = java_to_bedrock.into_iter().collect::<Result<_, _>>()?;
        let non_vanilla = CustomBlockRegistryPopulator::non_vanilla_state_overrides();
        if let Some(last) = non_vanilla.iter().map(|(state, _)| state.java_id()).max() {
            // The states between them are air
            let air = java_to_bedrock[0];
            java_to_bedrock.resize(last as usize + 1, air);
        }
        for (java_state, state) in non_vanilla {
            let identifier = state.block().identifier();
            let key = (identifier.to_string(), Self::custom_state_properties_string(state.as_ref()));
            match custom_states.get(&key) {
                Some(runtime_id) => java_to_bedrock[java_state.java_id() as usize] = *runtime_id,
                None => tracing::warn!("Unable to find custom block for {identifier}"),
            }
        }

        let block_of = |java_state: &str| {
            BlockState::by_identifier(java_state)
                .and_then(|state| bedrock_blocks.get(java_to_bedrock[state.java_id() as usize] as usize))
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
            replaced_vanilla_ids,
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

/// The name and the properties of a Bedrock block state
type SharedState = (Arc<str>, Arc<BedrockBlockStates>);

/// The names and properties that the palettes and the Java blocks have in common
#[derive(Default)]
struct SharedTexts {
    identifiers: HashSet<Arc<str>>,
    states: HashSet<Arc<BedrockBlockStates>>,
}

impl SharedTexts {
    fn state(&mut self, state: BedrockBlockState) -> SharedState {
        let states = state.states.into_iter().collect();
        (shared(&mut self.identifiers, state.identifier.into()), shared(&mut self.states, states))
    }
}

fn shared<T: ?Sized + Eq + std::hash::Hash>(known: &mut HashSet<Arc<T>>, value: Arc<T>) -> Arc<T> {
    if let Some(known) = known.get(&value) {
        return known.clone();
    }
    known.insert(value.clone());
    value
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
        matches!(block.state(state), Some(BedrockBlockStateValue::Byte(0)))
    };
    let mut frames = HashMap::new();
    for block in blocks {
        let glow = match &*block.identifier {
            "minecraft:frame" => false,
            "minecraft:glow_frame" => true,
            _ => continue,
        };
        if !off(block, "item_frame_map_bit") || !off(block, "item_frame_photo_bit") {
            continue;
        }
        if let Some(BedrockBlockStateValue::Int(facing)) = block.state("facing_direction") {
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
            .map(|entry| {
                let state = bedrock_state(String::new(), entry.get("states")).unwrap();
                let (identifier, states) = SharedTexts::default().state(state);
                BedrockBlock { runtime_id: 0, identifier, states }.properties()
            })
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
    fn every_block_state_has_its_boxes() {
        for file in ["collisions.nbt", "block_shapes.nbt"] {
            let boxes = BlockRegistryPopulator::load_boxes(file).unwrap();
            assert_eq!(boxes.len(), JavaBlock::vanilla_states(), "{file}");
        }
        Registries::load();
        let shape = |block| {
            let id = state(block, &[]).java_id();
            BlockRegistries::shapes().get().unwrap()[id as usize].clone()
        };
        // Tall grass can be clicked but not be stood on
        assert!(!shape("short_grass").is_empty() && shape("air").is_empty());
        assert!(BlockRegistries::get_collision(state("short_grass", &[]).java_id()).is_none());
        let collision = |block| BlockRegistries::get_collision(state(block, &[]).java_id()).unwrap();
        assert!(collision("stone").is_solid() && !collision("oak_slab").is_solid());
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
                assert_eq!(&*block.identifier == "minecraft:glow_frame", glow);
                assert!(found.insert(id));
            }
        }
    }

    #[test]
    fn every_version_has_a_block_for_every_java_state() {
        for (palette, protocol_version) in PALETTES {
            let blocks = blocks(protocol_version);
            assert_eq!(blocks.java_to_bedrock.len(), JavaBlock::vanilla_states(), "{palette}");
            for (id, block) in blocks.bedrock_blocks.iter().enumerate() {
                assert_eq!(block.runtime_id, id as i32);
            }
            let without_block = JavaBlock::all()
                .iter()
                .filter(|block| !block.id().ends_with("air"))
                .flat_map(JavaBlock::states)
                .find(|state| blocks.get_bedrock_block_id(state.java_id()) == blocks.bedrock_air.runtime_id);
            assert_eq!(without_block.map(|state| state.to_string()), None, "{palette}");
            assert_eq!(&*blocks.bedrock_moving_block.identifier, "minecraft:moving_block");
            let water = &blocks.bedrock_blocks[blocks.bedrock_water_id as usize];
            assert_eq!((&*water.identifier, water.properties().as_str()), ("minecraft:water", "liquid_depth=0"));
        }
    }

    #[test]
    fn versions_in_between_use_the_palette_below() {
        assert!(Arc::ptr_eq(&blocks(2168), &blocks(2169)));
        assert!(Arc::ptr_eq(&blocks(2259), &blocks(2300)));
        assert!(!Arc::ptr_eq(&blocks(2168), &blocks(2193)));
        assert!(BlockRegistries::blocks().get(2167).is_none());
    }

    #[test]
    fn older_versions_show_a_fallback() {
        let name = |protocol_version, block| {
            blocks(protocol_version).get_bedrock_block(state(block, &[]).java_id()).identifier.to_string()
        };
        assert_eq!(name(2259, "snow_bricks"), "minecraft:snow_bricks");
        assert_eq!(name(2225, "snow_bricks"), "minecraft:quartz_bricks");
        assert_eq!(name(2193, "ice_crystal"), "minecraft:small_amethyst_bud");
        assert_eq!(name(2168, "red_wool_stairs"), "minecraft:crimson_stairs");
        assert_eq!(name(2168, "cinnabar"), "minecraft:cinnabar");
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
