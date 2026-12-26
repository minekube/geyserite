//! Block registry populator
//!
//! Ported from: org/geysermc/geyser/registry/populator/BlockRegistryPopulator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/BlockRegistryPopulator.java
//!
//! The blocks of both games are in a table, see `block_table`. What comes on top are the custom blocks.

use std::collections::HashMap;
use std::sync::Arc;

use valence_nbt as vnbt;

use super::network_nbt::{read_gzip_nbt, to_network_nbt};
use super::{read_resource, PALETTES};
use crate::level::block::BlockState;
use crate::level::physics::BoundingBox;
use crate::registry::block::BlockRegistries;
use crate::registry::populator::custom_block_registry_populator::{
    CustomBlockRegistryPopulator, START_OFFSET, Stage as CustomBlockStage,
};
use crate::registry::bedrock_blocks::CustomBlockDefinition;
use crate::registry::{BedrockBlockState, BedrockBlockStateValue, BlockMappings, CustomBlockStates};
use crate::translator::collision::BlockCollision;
use geyserite_api::block::custom::{CustomBlockData, CustomBlockState};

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
        // Like Java, we don't start with custom blocks that don't fit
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
            let ids = states
                .iter()
                .filter_map(|state| {
                    let known = BlockState::by_identifier(state);
                    if known.is_none() {
                        tracing::warn!("Unknown block state {state} in {path}");
                    }
                    known.map(|state| state.java_id())
                });
            let mut ids: Box<[i32]> = ids.collect();
            ids.sort_unstable();
            ids
        };
        let _ = BlockRegistries::interactive().set(ids(interactions.always_consumes));
        let _ = BlockRegistries::interactive_may_build().set(ids(interactions.requires_may_build));
    }

    /// Ported from: `BlockRegistryPopulator.registerBedrockBlocks`
    fn register_bedrock_blocks() -> Result<(), String> {
        let blocks = CustomBlockRegistryPopulator::registered_blocks();
        let states = custom_states(&blocks)?;
        let overrides = Self::overrides(states)?;

        let mut definitions: Arc<[CustomBlockDefinition]> = Arc::default();
        for (palette, protocol_version) in PALETTES {
            definitions = custom_definitions(&blocks, protocol_version, definitions);
            let mappings =
                BlockMappings::new(palette, states, overrides.iter().copied(), definitions.clone())
                    .map_err(|error| format!("Blocks of Bedrock {palette}: {error}"))?;
            BlockRegistries::blocks().register(protocol_version, Arc::new(mappings));
        }
        Ok(())
    }

    /// Which custom block state is shown for a Java block state
    fn overrides(states: &CustomBlockStates) -> Result<Vec<(i32, usize)>, String> {
        let find = |state: &dyn CustomBlockState| {
            states.find(state.block().identifier(), &Self::custom_state_properties_string(state))
        };
        let mut overrides = Vec::new();
        for (java_id, state) in CustomBlockRegistryPopulator::vanilla_state_overrides() {
            let index = find(state.as_ref()).ok_or_else(|| {
                let properties = Self::custom_state_properties_string(state.as_ref());
                format!("There is no custom block state {} [{properties}]", state.block().identifier())
            })?;
            overrides.push((java_id, index));
        }
        for (java_state, state) in CustomBlockRegistryPopulator::non_vanilla_state_overrides() {
            match find(state.as_ref()) {
                Some(index) => overrides.push((java_state.java_id(), index)),
                None => tracing::warn!("Unable to find custom block for {}", state.block().identifier()),
            }
        }
        Ok(overrides)
    }

    fn custom_state_typed_properties(
        state: &dyn CustomBlockState,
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

    pub(super) fn custom_state_properties_string(state: &dyn CustomBlockState) -> String {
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

/// How a version defines these blocks. Most define them like the `previous` one, and share them.
fn custom_definitions(
    blocks: &[Arc<dyn CustomBlockData>],
    protocol_version: i32,
    previous: Arc<[CustomBlockDefinition]>,
) -> Arc<[CustomBlockDefinition]> {
    let definitions = blocks.iter().zip(START_OFFSET..).map(|(block, id)| {
        let data = CustomBlockRegistryPopulator::block_property_data(block.as_ref(), id, protocol_version);
        (block.identifier().into(), to_network_nbt(&data).into())
    });
    let definitions: Vec<CustomBlockDefinition> = definitions.collect();
    if *definitions == *previous { previous } else { definitions.into() }
}

/// The states of these blocks for all palettes
fn custom_states(blocks: &[Arc<dyn CustomBlockData>]) -> Result<&'static CustomBlockStates, String> {
    let states = blocks
        .iter()
        .flat_map(|block| CustomBlockRegistryPopulator::custom_block_states(block.as_ref()))
        .map(|entry| bedrock_state(&entry))
        .collect::<Result<Vec<_>, _>>()?;
    CustomBlockStates::new(states)
}

/// The newest version with these custom blocks
#[cfg(test)]
pub(crate) fn mappings_with_blocks(blocks: &[Arc<dyn CustomBlockData>]) -> BlockMappings {
    let (newest, _) = PALETTES[PALETTES.len() - 1];
    BlockMappings::new(newest, custom_states(blocks).unwrap(), [], Arc::default()).unwrap()
}

/// An entry of a block palette
pub(super) fn bedrock_state(entry: &vnbt::Compound) -> Result<BedrockBlockState, String> {
    let Some(vnbt::Value::String(identifier)) = entry.get("name") else {
        return Err("There is a block without a name".to_string());
    };
    let states = match entry.get("states") {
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
    Ok(BedrockBlockState { identifier: identifier.clone(), states })
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::level::block::java_block::state;
    use crate::level::block::JavaBlock;
    use crate::registry::custom_types::CustomSkull;
    use crate::registry::{BedrockBlock, BedrockBlockStates, Registries};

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
                let states = BedrockBlockStates::write(&bedrock_state(entry).unwrap().states);
                BedrockBlock { states: BedrockBlockStates::new(states.leak()), ..Default::default() }.properties()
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
    fn versions_share_the_definitions_of_custom_blocks_until_they_differ() {
        use crate::level::block::{GeyserCustomBlockComponents, GeyserCustomBlockData};
        use geyserite_api::block::custom::component::BoxComponent;

        let components = GeyserCustomBlockComponents::builder()
            .collision_boxes(vec![BoxComponent::new(-8.0, 0.0, -8.0, 4.0, 8.0, 16.0)])
            .unwrap()
            .build();
        let block = GeyserCustomBlockData::builder().name("box".to_string()).components(components);
        let blocks: [Arc<dyn CustomBlockData>; 1] = [block.build().unwrap()];

        let mut all: Vec<Arc<[CustomBlockDefinition]>> = vec![Arc::default()];
        for (_, version) in PALETTES {
            let definitions = custom_definitions(&blocks, version, all[all.len() - 1].clone());
            let data = CustomBlockRegistryPopulator::block_property_data(blocks[0].as_ref(), START_OFFSET, version);
            assert_eq!(*definitions, [(blocks[0].identifier().into(), to_network_nbt(&data).into())]);
            all.push(definitions);
        }
        all.dedup_by(|left, right| Arc::ptr_eq(left, right));
        // Nothing, before and since 26.60
        assert_eq!(all.len(), 3);
    }

    #[test]
    fn the_blocks_that_do_something_are_the_ones_of_the_file() {
        Registries::load();
        let file: serde_json::Value =
            serde_json::from_slice(&read_resource("resources/mappings/interactions.json").unwrap()).unwrap();
        for (name, ids) in [
            ("always_consumes", BlockRegistries::interactive()),
            ("requires_may_build", BlockRegistries::interactive_may_build()),
        ] {
            let ids = ids.get().unwrap();
            let states = file[name].as_array().unwrap();
            assert_eq!(ids.len(), states.len(), "{name}");
            for state in states {
                let id = BlockState::by_identifier(state.as_str().unwrap()).unwrap().java_id();
                assert!(ids.binary_search(&id).is_ok(), "{state}");
            }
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

        for (_, version) in PALETTES {
            let blocks = blocks(version);
            let mut found = HashSet::new();
            for glow in [false, true] {
                for facing in (0..6).map(Direction::from_id) {
                    let id = blocks.item_frame(glow, facing).unwrap();
                    let block = blocks.block(id as i32).unwrap();
                    assert_eq!(block.identifier == "minecraft:glow_frame", glow);
                    assert_eq!(block.state("facing_direction"), Some(BedrockBlockStateValue::Int(facing as i32)));
                    assert!(found.insert(id));
                }
            }
        }
    }

    #[test]
    fn every_version_has_a_block_for_every_java_state() {
        for (palette, protocol_version) in PALETTES {
            let blocks = blocks(protocol_version);
            assert_eq!(blocks.blocks().count(), blocks.len(), "{palette}");
            for (id, block) in blocks.blocks().enumerate() {
                assert_eq!(block.runtime_id, id as i32);
            }
            let without_block = JavaBlock::all()
                .iter()
                .filter(|block| !block.id().ends_with("air"))
                .flat_map(JavaBlock::states)
                .find(|state| blocks.get_bedrock_block_id(state.java_id()) == blocks.bedrock_air.runtime_id);
            assert_eq!(without_block.map(|state| state.to_string()), None, "{palette}");
            assert_eq!(blocks.bedrock_moving_block.identifier, "minecraft:moving_block");
            let water = blocks.block(blocks.bedrock_water_id).unwrap();
            assert_eq!((water.identifier, water.properties().as_str()), ("minecraft:water", "liquid_depth=0"));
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
        assert_eq!([2168, 2193, 2225, 2259].map(|version| blocks(version).block_properties().count()), [0, 98, 98, 125]);
        for (name, nbt) in blocks(2259).block_properties() {
            assert!(name.starts_with("minecraft:"), "{name}");
            assert_eq!(nbt[..2], [10, 0]);
        }
    }
}
