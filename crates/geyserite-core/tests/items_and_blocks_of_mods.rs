//! Registers an item and blocks that vanilla Java doesn't have, as an extension does, and starts
//! the registries as the real program does. It is on its own because the registries are only
//! filled once in a process.

#![expect(clippy::unwrap_used, reason = "it is a test")]

use std::io::Write;
use std::sync::{Arc, Mutex};

use geyserite_api::block::custom::nonvanilla::JavaBoundingBox;
use geyserite_api::item::custom::v2::add_component;
use geyserite_api::item::custom::v2::component::geyser::{block_placer, GeyserBlockPlacer};
use geyserite_api::util::Holders;
use geyserite_api::{
    CreativeCategory, CustomItemBedrockOptionsBuilder, CustomItemDefinitionBuilder, EventRegistrar,
    GeyserDefineCustomBlocksEvent, GeyserDefineCustomItemsEvent, Identifier, NonVanillaCustomItemDefinitionBuilder,
};
use geyserite_core::config::GeyserConfig;
use geyserite_core::inventory::GeyserItemStack;
use geyserite_core::item::custom_v2::{
    GeyserCustomItemBedrockOptionsBuilder, GeyserNonVanillaCustomItemDefinitionBuilder,
};
use geyserite_core::item::ResolvableComponent;
use geyserite_core::level::block::java_block::JavaBlock;
use geyserite_core::level::block::{is_waterlogged, BlockState, GeyserCustomBlockData, GeyserJavaBlockState};
use geyserite_core::level::physics::BoundingBox;
use geyserite_core::network::SUPPORTED_PROTOCOLS;
use geyserite_core::registry::java::{JavaRegistries, JavaRegistryProvider};
use geyserite_core::registry::{BlockRegistries, ItemRegistries};
use geyserite_core::Geyser;
use geyserite_protocol_java::data::{DataComponentValue, HolderSet};

const ITEM_ID: i32 = 9000;
const BLOCK_ID: i32 = 5000;
const CHEST: &str = "minecraft:chest[facing=north,type=single,waterlogged=false]";

fn define_blocks(event: &mut GeyserDefineCustomBlocksEvent) {
    let name = "crate".to_string();
    let open = "open".to_string();
    let block = GeyserCustomBlockData::non_vanilla_builder("mymod").name(name);
    let block = block.boolean_property(open.clone()).build().unwrap();
    event.register(block.clone()).unwrap();

    // Another look for a block of vanilla
    let state = block.block_state_builder().boolean_property(open.clone(), false);
    event.register_override_by_identifier(CHEST.to_string(), Box::new(state.build().unwrap())).unwrap();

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
        event.register_override_by_state(java, Box::new(state.build().unwrap())).unwrap();
    }
}

fn define_items(event: &mut GeyserDefineCustomItemsEvent) {
    let id = Identifier::parse("mymod:crate").unwrap();
    let mut item = GeyserNonVanillaCustomItemDefinitionBuilder::new(id.clone(), id.clone(), ITEM_ID);
    let mut options = GeyserCustomItemBedrockOptionsBuilder::default();
    options.creative_category(CreativeCategory::Construction);
    item.bedrock_options(Box::new(options)).unwrap();
    add_component(&mut item, &block_placer(), GeyserBlockPlacer::new(id, false)).unwrap();
    event.register_non_vanilla(Box::new(item).build_non_vanilla().unwrap()).unwrap();
}

/// Keeps what is logged
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().write(bytes)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn items_and_blocks_of_mods_are_loaded_for_every_version() {
    let log = Log::default();
    let writer = log.clone();
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .init();
    let geyser = Geyser::init(GeyserConfig::default(), None);
    geyser.event_bus().subscribe(define_blocks);
    geyser.event_bus().subscribe(define_items);
    geyser.load_registries().await;

    // The same numbers as in Java, which has 7 custom blocks and 199 overrides without the mod
    let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    for line in [
        "Registered 200 custom block overrides.",
        "Registered 2 custom block item overrides.",
        "Registered 2 non-vanilla block overrides.",
        "Registered 8 custom blocks.",
    ] {
        assert!(log.contains(line), "{line} is missing in:\n{log}");
    }

    let first = JavaBlock::vanilla_states() as i32 + 3;
    for version in SUPPORTED_PROTOCOLS {
        let version = version.protocol;
        let blocks = BlockRegistries::get_mappings(version).unwrap();
        let block = |id| blocks.get_bedrock_block(first + id);
        assert_eq!((block(0).identifier, block(1).identifier), ("mymod:crate", "mymod:crate"));
        assert_ne!(block(0).runtime_id, block(1).runtime_id);
        let state = |open| blocks.custom_state_id("mymod:crate", open);
        assert_eq!(state("open=0"), Some(block(0).runtime_id as u32));
        assert_eq!(state("open=1"), Some(block(1).runtime_id as u32));
        let chest = BlockState::by_identifier(CHEST).unwrap().java_id();
        assert_eq!(blocks.get_bedrock_block_id(chest), block(0).runtime_id);
        assert_eq!(blocks.get_vanilla_bedrock_block(chest).identifier, "minecraft:chest");
        assert_eq!(blocks.get_vanilla_bedrock_block(first).identifier, "mymod:crate");
        assert_eq!(
            [chest, first, first + 1, 0, -1].map(|id| blocks.is_replaced(id)),
            [true, false, false, false, false]
        );
        assert_eq!(blocks.custom_block_count(), 8);
        // Between and after them is air, the last ones of vanilla still have their own block
        for gap in [-3, -1, 2] {
            assert_eq!(block(gap).identifier, "minecraft:air");
        }
        assert_ne!(block(-4).identifier, "minecraft:air");
        // The client gets the definition of the block and knows the order of the palette
        let properties = blocks.block_properties();
        let crates: Vec<_> = properties.filter(|(name, _)| *name == "mymod:crate").collect();
        assert_eq!(crates.len(), 1);
        assert!(crates[0].1.windows(4).any(|part| part == b"open"));

        let items = ItemRegistries::get_mappings(version).unwrap();
        let mapping = items.get_mapping(ITEM_ID).unwrap();
        assert!(items.is_non_vanilla(ITEM_ID));
        assert_eq!(mapping.java_identifier, "mymod:crate");
        assert_eq!(GeyserItemStack::new(ITEM_ID, 1).max_stack_size(), 1);
        let definitions: Vec<_> = items
            .custom_item_definitions(version)
            .filter(|item| i32::from(item.runtime_id) == mapping.bedrock_runtime_id)
            .collect();
        assert_eq!(definitions.len(), 1, "{version}");
        assert_eq!(definitions[0].identifier, "mymod:crate");
        let data = &definitions[0].component_data;
        assert!(data.windows(12).any(|part| part == b"block_placer"));
        // The block doesn't have a second item
        let entries = items.creative_items().filter(|it| it.item.runtime_id == mapping.bedrock_runtime_id);
        assert_eq!(entries.count(), 1);
        assert!(!items.custom_block_items().items.contains_key("mymod:crate"));
    }

    // What doesn't depend on the version
    assert!(!is_waterlogged(first) && is_waterlogged(first + 1));
    let collision = BlockRegistries::get_collision(first).unwrap();
    assert_eq!(collision.bounding_boxes(), [BoundingBox::new(0.5, 0.25, 0.5, 1.0, 0.5, 1.0)]);
    assert_eq!(BlockState::from_java_id(first).identifier(), Some("mymod:crate"));
    let registries = JavaRegistryProvider::default();
    assert_eq!(registries.registry(JavaRegistries::BLOCK).id("mymod:crate"), Some(BLOCK_ID));
    assert_eq!(registries.registry(JavaRegistries::ITEM).key(ITEM_ID), Some("mymod:crate"));

    // An item of a mod can name others of it, a server that lacks one can't tell what it means
    let holders = |names: [&str; 2]| {
        let ids = names.map(|name| Identifier::parse(name).unwrap());
        ResolvableComponent::repairable(Holders::of_many(ids).unwrap()).resolve(&registries)
    };
    let ids = HolderSet::Direct(vec![ITEM_ID, 1]);
    assert_eq!(holders(["mymod:crate", "minecraft:stone"]), Some(DataComponentValue::HolderSet(ids)));
    assert_eq!(holders(["mymod:crate", "mymod:unknown"]), None);
}
