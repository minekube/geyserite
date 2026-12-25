//! Registers an item and blocks that vanilla Java doesn't have, as an extension does, and starts
//! the registries as the real program does. It is on its own because the registries are only
//! filled once in a process.

use geyserite_api::block::custom::nonvanilla::JavaBoundingBox;
use geyserite_api::block::custom::CustomBlockData;
use geyserite_api::item::custom::v2::add_component;
use geyserite_api::item::custom::v2::component::geyser::{block_placer, GeyserBlockPlacer};
use geyserite_api::{
    CreativeCategory, CustomItemBedrockOptionsBuilder, CustomItemDefinitionBuilder, EventBus,
    GeyserDefineCustomBlocksEvent, GeyserDefineCustomItemsEvent, Identifier,
    NonVanillaCustomItemDefinitionBuilder,
};
use geyserite_core::config::GeyserConfig;
use geyserite_core::item::custom_v2::{
    GeyserCustomItemBedrockOptionsBuilder, GeyserNonVanillaCustomItemDefinitionBuilder,
};
use geyserite_core::level::block::java_block::JavaBlock;
use geyserite_core::level::block::{BlockState, GeyserCustomBlockData, GeyserJavaBlockState};
use geyserite_core::network::SUPPORTED_PROTOCOLS;
use geyserite_core::registry::{BlockRegistries, ItemRegistries};
use geyserite_core::Geyser;

const ITEM_ID: i32 = 9000;
const BLOCK_ID: i32 = 5000;

fn define_blocks(event: &mut GeyserDefineCustomBlocksEvent) {
    let name = "crate".to_string();
    let open = "open".to_string();
    let block = GeyserCustomBlockData::non_vanilla_builder("mymod").name(name);
    let block = block.boolean_property(open.clone()).build().unwrap();
    event.register(block.clone()).unwrap();

    let first = JavaBlock::vanilla_states() as i32 + 3;
    for (java_id, is_open) in [(first, false), (first + 1, true)] {
        let state = block.block_state_builder().boolean_property(open.clone(), is_open);
        let mut java = GeyserJavaBlockState::builder();
        java.identifier(format!("mymod:crate[open={is_open}]")).java_id(java_id);
        java.state_group_id(BLOCK_ID).block_hardness(2.0).waterlogged(is_open);
        java.collision(vec![JavaBoundingBox {
            middle_x: 0.5,
            middle_y: 0.25,
            middle_z: 0.5,
            size_x: 1.0,
            size_y: 0.5,
            size_z: 1.0,
        }]);
        let java = Box::new(java.build().unwrap());
        event.register_override_by_state(java, state.build().unwrap()).unwrap();
    }
}

fn define_items(event: &mut GeyserDefineCustomItemsEvent) {
    let id = Identifier::parse("mymod:crate").unwrap();
    let mut item =
        GeyserNonVanillaCustomItemDefinitionBuilder::new(id.clone(), id.clone(), ITEM_ID);
    let mut options = GeyserCustomItemBedrockOptionsBuilder::default();
    options.creative_category(CreativeCategory::Construction);
    item.bedrock_options(Box::new(options));
    add_component(&mut item, &block_placer(), GeyserBlockPlacer::new(id, false)).unwrap();
    event.register_non_vanilla(Box::new(item).build_non_vanilla().unwrap()).unwrap();
}

#[tokio::test]
async fn items_and_blocks_of_mods_are_loaded_for_every_version() {
    let geyser = Geyser::init(GeyserConfig::default(), None);
    geyser.event_bus().subscribe(define_blocks);
    geyser.event_bus().subscribe(define_items);
    geyser.load_registries().await;

    let first = JavaBlock::vanilla_states() as i32 + 3;
    for version in SUPPORTED_PROTOCOLS {
        let version = version.protocol;
        let blocks = BlockRegistries::get_mappings(version).unwrap();
        assert_eq!(blocks.java_to_bedrock.len() as i32, first + 2, "{version}");
        let block = |id| blocks.get_bedrock_block(first + id);
        assert_eq!((block(0).identifier.as_str(), block(1).identifier.as_str()), ("mymod:crate", "mymod:crate"));
        assert_ne!(block(0).runtime_id, block(1).runtime_id);
        let state = |open| blocks.custom_state_id("mymod:crate", open);
        assert_eq!(state("open=0"), Some(block(0).runtime_id as u32));
        assert_eq!(state("open=1"), Some(block(1).runtime_id as u32));
        // Between and after them is air, the last ones of vanilla still have their own block
        for gap in [-3, -1, 2] {
            assert_eq!(block(gap).identifier, "minecraft:air");
        }
        assert_ne!(block(-4).identifier, "minecraft:air");
        // The client gets the definition of the block and knows the order of the palette
        let properties = blocks.custom_block_properties.iter();
        let crates: Vec<_> = properties.filter(|(name, _)| name == "mymod:crate").collect();
        assert_eq!(crates.len(), 1);
        assert!(crates[0].1.windows(4).any(|part| part == b"open"));

        let items = ItemRegistries::get_mappings(version).unwrap();
        let mapping = items.get_mapping(ITEM_ID).unwrap();
        assert!(items.is_non_vanilla(ITEM_ID));
        assert_eq!((mapping.java_identifier.as_str(), mapping.stack_size), ("mymod:crate", 1));
        let definitions: Vec<_> = items
            .custom_item_definitions(version)
            .filter(|item| i32::from(item.runtime_id) == mapping.bedrock_runtime_id)
            .collect();
        assert_eq!(definitions.len(), 1, "{version}");
        assert_eq!(definitions[0].identifier, "mymod:crate");
        let data = &definitions[0].component_data;
        assert!(data.windows(12).any(|part| part == b"block_placer"));
        // The block doesn't have a second item
        let entries = items.creative_items().iter();
        let entries = entries.filter(|it| it.item.runtime_id == mapping.bedrock_runtime_id);
        assert_eq!(entries.count(), 1);
        assert!(!items.custom_block_items().items.contains_key("mymod:crate"));
    }

    // What doesn't depend on the version
    assert_eq!(BlockRegistries::waterlogged_states().get(&first), None);
    assert_eq!(BlockRegistries::waterlogged_states().get(&(first + 1)), Some(true));
    let collision = BlockRegistries::get_collision(first).unwrap();
    let boxes = collision.bounding_boxes();
    assert_eq!((boxes.len(), boxes[0].middle_y, boxes[0].size_y), (1, 0.25, 0.5));
    assert_eq!(BlockState::from_java_id(first).identifier(), Some("mymod:crate"));
    assert_eq!(JavaBlock::by_registry_id(BLOCK_ID).unwrap().identifier(), "mymod:crate");
}
