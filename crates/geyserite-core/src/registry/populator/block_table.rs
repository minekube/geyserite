//! Makes `tables/blocks.bin` from the palettes of Bedrock and the mappings, and tests what is read from it
//!
//! `blocks.nbt` says which block of the newest Bedrock version belongs to every Java block state.
//! Each older version first replaces what is too new for it, then its palette has the runtime ID.
//!
//! Ported from: org/geysermc/geyser/registry/populator/BlockRegistryPopulator.java

use std::collections::HashMap;
use std::sync::Arc;

use valence_nbt::{Compound, Value};

use super::block::bedrock_state;
use super::conversion::ConversionHelper;
use super::network_nbt::{read_gzip_nbt, to_network_nbt, unzip};
use super::{CustomBlockRegistryPopulator, PALETTES};
use crate::level::block::JavaBlock;
use crate::registry::bedrock_blocks::hash;
use crate::registry::custom_types::CustomSkull;
use crate::registry::{
    BedrockBlockState, BedrockBlockStateValue, BedrockBlockStates, BlockMappings, CustomBlockStates,
};
use crate::tables::making::{self, Distinct};

const DATA_DRIVEN_PALETTES: [&str; 3] = ["26_50", "26_60", "26_70"];

/// The blocks of a version in the order of the runtime IDs, and the runtime ID of every Java block state
struct Palette {
    blocks: Vec<BedrockBlockState>,
    java_to_bedrock: Vec<usize>,
}

/// The entries of the only list that a file has
fn read_list(path: &str, name: &str) -> Vec<Compound> {
    match read_gzip_nbt(path).unwrap().remove(name) {
        Some(Value::List(valence_nbt::List::Compound(entries))) => entries,
        _ => panic!("{path} has no list {name}"),
    }
}

/// What every Java block state is in the newest Bedrock version
fn newest_bedrock_states() -> Vec<BedrockBlockState> {
    let blocks = JavaBlock::all().iter().flat_map(|block| block.states().map(move |_| block));
    let entries = read_list("resources/mappings/blocks.nbt", "bedrock_mappings");
    assert_eq!(entries.len(), JavaBlock::vanilla_states());
    let state = |(block, entry): (&JavaBlock, &Compound)| {
        let name = match entry.get("bedrock_identifier") {
            Some(Value::String(name)) => name,
            _ => block.id(),
        };
        let mut palette_entry = Compound::new();
        palette_entry.insert("name".to_string(), Value::String(format!("minecraft:{name}")));
        if let Some(states) = entry.get("state") {
            palette_entry.insert("states".to_string(), states.clone());
        }
        bedrock_state(&palette_entry).unwrap()
    };
    blocks.zip(&entries).map(state).collect()
}

fn read_palette(
    (palette, protocol_version): (&str, i32),
    java_blocks: &[BedrockBlockState],
    custom: &[BedrockBlockState],
) -> Palette {
    let entries = read_list(&format!("resources/bedrock/block_palette.{palette}.nbt"), "blocks");
    let mut blocks: Vec<_> = entries.iter().map(|entry| bedrock_state(entry).unwrap()).collect();
    drop(entries);
    if !custom.is_empty() {
        // The client sorts its blocks by the hash of their name
        blocks.extend_from_slice(custom);
        blocks.sort_by_cached_key(|block| hash(&block.identifier));
    }

    let mut runtime_ids = HashMap::new();
    for (runtime_id, block) in blocks.iter().enumerate() {
        assert_eq!(runtime_ids.insert(block, runtime_id), None, "{palette} has {block:?} twice");
    }
    let helper = ConversionHelper::for_protocol_version(protocol_version);
    let java_to_bedrock = java_blocks.iter().zip(0..).map(|(newest, java_id)| {
        let state = helper.map_or_else(|| newest.clone(), |helper| helper.remap_block(newest.clone()));
        *runtime_ids.get(&state).unwrap_or_else(|| {
            let java = crate::level::block::BlockState::from_java_id(java_id);
            panic!("{palette} lacks {java}\nOriginal: {newest:?}\nUpdated: {state:?}")
        })
    });
    let java_to_bedrock = java_to_bedrock.collect();
    Palette { blocks, java_to_bedrock }
}

/// What the client has to know about blocks that aren't built into it. Bedrock itself has such
/// blocks since 26.50.
fn data_driven_blocks(palette: &str) -> Vec<Vec<u8>> {
    if !DATA_DRIVEN_PALETTES.contains(&palette) {
        return Vec::new();
    }
    let path = format!("resources/bedrock/data_driven_blocks.{palette}.nbt");
    let mut blocks: Vec<_> = read_gzip_nbt(&path).unwrap().into_iter().collect();
    // Java sends them in the order of the file, which our maps don't keep
    let file = unzip(&path).unwrap();
    blocks.sort_by_cached_key(|(name, _)| {
        let entry = [&[10][..], &(name.len() as u16).to_be_bytes(), name.as_bytes()].concat();
        let places: Vec<_> = file.windows(entry.len()).enumerate().filter(|(_, bytes)| *bytes == entry).collect();
        assert_eq!(places.len(), 1, "{path} should have {name} once");
        places[0].0
    });
    let blocks = blocks.into_iter().map(|(name, value)| match value {
        Value::Compound(block) => [name.into_bytes(), to_network_nbt(&block)],
        _ => panic!("{palette} has no definition of {name}"),
    });
    blocks.flatten().collect()
}

#[test]
fn blocks_table_fits() {
    let java_blocks = newest_bedrock_states();
    let (mut identifiers, mut states) = (Distinct::default(), Distinct::default());
    let mut different = Distinct::default();
    let (mut palettes, mut java, mut data_driven) = (Vec::new(), Vec::new(), Vec::new());
    for version in PALETTES {
        let palette = read_palette(version, &java_blocks, &[]);
        assert!(palette.blocks.is_sorted_by_key(|block| hash(&block.identifier)), "{version:?}");
        palettes.push(making::numbers::<2>(palette.blocks.iter().map(|block| {
            let identifier = identifiers.number_of(&block.identifier);
            let states = states.number_of(BedrockBlockStates::write(&block.states));
            different.number_of(making::numbers::<2>([identifier, states]))
        })));
        java.push(making::numbers::<2>(palette.java_to_bedrock));
        data_driven.push(making::parts(data_driven_blocks(version.0)));
    }
    // In the order of `bedrock_blocks::part`
    let table = making::parts([
        making::parts(identifiers.parts),
        making::parts(states.parts),
        different.parts.concat(),
        making::parts(palettes),
        making::parts(java),
        making::parts(data_driven),
        making::parts(PALETTES.map(|(palette, _)| palette)),
    ]);
    making::check("blocks.bin", include_bytes!("../../../tables/blocks.bin"), &table);
}

/// Compares what the program uses with what the files have
fn assert_same_blocks(mappings: &BlockMappings, expected: &Palette, version: &str) {
    assert_eq!(mappings.len(), expected.blocks.len(), "{version}");
    for ((block, expected), runtime_id) in mappings.blocks().zip(&expected.blocks).zip(0..) {
        assert_eq!((block.runtime_id, block.identifier), (runtime_id, &*expected.identifier), "{version}");
        let states: Vec<_> = block.states.iter().map(|(name, value)| (name.to_string(), value)).collect();
        assert!(
            states.iter().map(|(name, value)| (name, value)).eq(&expected.states),
            "{version} has {block:?} instead of {expected:?}"
        );
    }
}

#[test]
fn every_version_has_the_blocks_of_its_files() {
    let java_blocks = newest_bedrock_states();
    let custom = CustomBlockStates::new([]).unwrap();
    for palette in PALETTES {
        let expected = read_palette(palette, &java_blocks, &[]);
        let mappings = BlockMappings::new(palette.0, custom, [], Arc::default()).unwrap();
        assert_same_blocks(&mappings, &expected, palette.0);
        for (java_id, expected) in (0..).zip(expected.java_to_bedrock) {
            assert_eq!(mappings.get_bedrock_block_id(java_id), expected as i32, "{palette:?} {java_id}");
            assert_eq!(mappings.runtime_id_of(expected), expected as i32);
        }
        let properties = mappings.block_properties().flat_map(|(name, nbt)| [name.as_bytes().to_vec(), nbt.to_vec()]);
        assert!(properties.eq(data_driven_blocks(palette.0)), "{palette:?}");
    }
}

/// Custom blocks are put into the palette of the table, which has to be the same as sorting all of them
#[test]
fn the_palette_with_custom_blocks_is_the_sorted_one() {
    let skulls = ["abc", "def", "0123"].map(|hash| CustomSkull::new(hash).unwrap());
    let custom: Vec<_> = skulls
        .iter()
        .flat_map(|skull| CustomBlockRegistryPopulator::custom_block_states(skull.block.as_ref()))
        .map(|entry| bedrock_state(&entry).unwrap())
        .collect();
    let states = CustomBlockStates::new(custom.clone()).unwrap();
    // One Java state is shown as a custom block, and a mod adds one after a gap
    let (overridden, added) = (1234, JavaBlock::vanilla_states() as i32 + 1);
    let shown = states.find(skulls[1].identifier(), &skulls[1].floor_state(3)).unwrap();

    let java_blocks = newest_bedrock_states();
    for palette in PALETTES {
        let expected = read_palette(palette, &java_blocks, &custom);
        let overrides = [(added, shown), (overridden, shown)];
        let mappings = BlockMappings::new(palette.0, states, overrides, Arc::default()).unwrap();

        assert_same_blocks(&mappings, &expected, palette.0);
        let custom_id = mappings.custom_state_id(skulls[1].identifier(), &skulls[1].floor_state(3)).unwrap();
        let block = mappings.block(custom_id as i32).unwrap();
        assert_eq!((block.identifier, block.properties()), (skulls[1].identifier(), skulls[1].floor_state(3)));
        for (java_id, expected) in (0..).zip(expected.java_to_bedrock) {
            let expected = if java_id == overridden { custom_id as i32 } else { expected as i32 };
            assert_eq!(mappings.get_bedrock_block_id(java_id), expected, "{palette:?} {java_id}");
        }
        let without_custom = read_palette(palette, &java_blocks, &[]).java_to_bedrock;
        for (java_id, vanilla) in (0..).zip(without_custom).filter(|(java_id, _)| *java_id != overridden) {
            assert_eq!(mappings.runtime_id_of(vanilla), mappings.get_bedrock_block_id(java_id));
        }
        assert_eq!(mappings.get_bedrock_block_id(added), custom_id as i32);
        for unknown in [-1, added - 1, added + 1] {
            assert_eq!(mappings.get_bedrock_block(unknown).identifier, "minecraft:air");
        }
        assert!(mappings.block(-1).is_none() && mappings.block(mappings.len() as i32).is_none());
    }
}

#[test]
fn custom_blocks_cannot_be_there_twice() {
    let block = |identifier: &str| BedrockBlockState { identifier: identifier.to_string(), states: Default::default() };
    assert!(CustomBlockStates::new([block("mod:a"), block("mod:b"), block("mod:a")]).is_err());
    let stone = CustomBlockStates::new([block("minecraft:stone")]).unwrap();
    assert!(BlockMappings::new(PALETTES[0].0, stone, [], Arc::default()).is_err());
}

#[test]
fn a_version_without_a_table_is_noticed() {
    let custom = CustomBlockStates::new([]).unwrap();
    assert!(BlockMappings::new("26_30", custom, [], Arc::default()).is_err());
}

/// Every head has 21 of them
#[test]
fn equal_text_of_custom_states_is_kept_once() {
    let states = ["mod:a", "mod:b"].into_iter().flat_map(|identifier| {
        [1, 2].map(|number| BedrockBlockState {
            identifier: identifier.to_string(),
            states: [("number".to_string(), BedrockBlockStateValue::Int(number))].into_iter().collect(),
        })
    });
    let states = CustomBlockStates::new(states).unwrap();
    let mappings = BlockMappings::new(PALETTES[0].0, states, [], Arc::default()).unwrap();
    let block = |identifier, number| {
        let id = mappings.custom_state_id(identifier, &format!("number={number}")).unwrap();
        mappings.block(id as i32).unwrap()
    };
    assert!(std::ptr::eq(block("mod:a", 1).identifier, block("mod:a", 2).identifier));
    assert!(std::ptr::eq(block("mod:a", 1).states.bytes(), block("mod:b", 1).states.bytes()));
    assert_eq!(block("mod:b", 2).properties(), "number=2");
}
