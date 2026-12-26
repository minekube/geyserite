//! Compares the blocks of items between the Bedrock versions. Only the registries are used, so it
//! doesn't matter how these keep their data.

#![expect(clippy::unwrap_used, reason = "it is a test")]

use std::collections::BTreeSet;

use geyserite_core::registry::{BedrockBlock, BlockMappings, BlockRegistries, ItemRegistries, Registries};

/// Those that Geyser supports: 26.40, 26.50, 26.60 and 26.70
const VERSIONS: [i32; 4] = [2168, 2193, 2225, 2259];

fn block(blocks: &BlockMappings, id: Option<i32>) -> Option<BedrockBlock> {
    id.map(|id| blocks.block(id).unwrap())
}

/// New versions add blocks and states, but no item of Java places another block because of that.
/// Only items that an old version doesn't know are shown as something else there.
#[test]
fn items_place_the_same_blocks_in_newer_versions() {
    Registries::load();
    let load = |version| {
        (ItemRegistries::get_mappings(version).unwrap(), BlockRegistries::get_mappings(version).unwrap())
    };
    let (mut compared, mut replaced, mut own_items) = (0, 0, BTreeSet::new());
    let (newest_items, newest_blocks) = load(VERSIONS[3]);
    for version in &VERSIONS[..3] {
        let (items, blocks) = load(*version);
        assert_eq!(items.iter().count(), newest_items.iter().count());
        for old in items.iter() {
            let name = format!("{} in {version}", old.java_identifier);
            let new = newest_items.get_by_identifier(old.java_identifier).unwrap();
            if old.bedrock_identifier != new.bedrock_identifier {
                // It has the name of the real item
                assert!(old.translation_string.is_some(), "{name}: {}", old.bedrock_identifier);
                replaced += 1;
                continue;
            }
            // Items of blocks have a negative id. Some get an own item in a newer version, which
            // then has no block.
            if (old.bedrock_runtime_id < 0) != (new.bedrock_runtime_id < 0) {
                assert!(new.bedrock_block_runtime_id.is_none(), "{name}");
                own_items.insert(new.java_identifier.to_string());
                continue;
            }
            let old_block = block(&blocks, old.bedrock_block_runtime_id);
            let new_block = block(&newest_blocks, new.bedrock_block_runtime_id);
            assert_eq!(old_block.is_some(), new_block.is_some(), "{name}");
            let (Some(old_block), Some(new_block)) = (old_block, new_block) else { continue };
            assert_eq!(old_block.identifier, new_block.identifier, "{name}");
            for (state, value) in old_block.states.iter() {
                assert_eq!(new_block.state(state), Some(value), "{state} of {name}");
            }
            compared += 1;
        }
    }
    println!("{compared} blocks are the same, {replaced} items are replaced");
    assert_eq!(own_items, BTreeSet::from(["minecraft:ice_crystal", "minecraft:icicle"].map(str::to_string)));
    assert!(compared > 2500 && replaced > 0);
}
