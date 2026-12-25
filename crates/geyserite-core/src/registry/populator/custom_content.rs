//! What custom items and custom blocks add to the items of a Bedrock version: the custom content
//! of `ItemRegistryPopulator.populate`
//!
//! Ported from: org/geysermc/geyser/registry/populator/ItemRegistryPopulator.java

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use bedrock_protocol_rs::packet::{
    CreativeItemCategory, CreativeItemData, CreativeItemGroup, ItemData, ItemDefinition, ItemVersion,
};
use geyserite_api::block::custom::CustomBlockData;
use geyserite_api::event::lifecycle::CustomItemDefinitionRegistrar;
use geyserite_api::item::custom::v2::component::geyser::{block_placer, GeyserBlockPlacer};
use geyserite_api::item::custom::v2::{
    CustomItemBedrockOptionsBuilder, CustomItemDefinitionBuilder,
};
use geyserite_api::{CreativeCategory, Identifier};
use geyserite_protocol_java::data::DataComponentType;

use super::custom_item::CustomItemRegistry;
use super::custom_item_context::CustomItemContext;
use super::network_nbt::to_network_nbt;
use super::{get_bedrock_item_definitions, BlockRegistryPopulator, CustomBlockRegistryPopulator};
use crate::item::component_converters::resolvable_components;
use crate::item::{CustomItems, GeyserCustomMappingData, BEDROCK_MAX_STACK_SIZE};
use crate::item::custom_v2::{GeyserCustomItemBedrockOptionsBuilder, GeyserCustomItemDefinitionBuilder};
use crate::registry::r#type::NonVanillaItem;
use crate::registry::{BlockRegistries, ItemMapping, ItemRegistries};
use crate::translator::item::ItemMappings;

const PLAYER_HEAD: &str = "minecraft:player_head";

/// The items that custom blocks are in an inventory
#[derive(Debug, Clone, Default)]
pub struct CustomBlockItems {
    /// By the identifiers of their blocks
    pub items: HashMap<String, CustomBlockItem>,
    /// Java items that are shown as a custom block, with the identifier of the block
    pub overrides: HashMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct CustomBlockItem {
    pub definition: ItemDefinition,
    /// The block it is on its own. Not for heads, which place their block with a component.
    pub block_runtime_id: i32,
}

/// Has to be called after the vanilla items and all blocks were loaded. Problems with an item are the
/// same for every Bedrock version, so they are only logged for the first one.
pub fn populate(custom_items: &CustomItemRegistry, protocol: i32, is_first: bool) {
    let Some(mut mappings) = ItemRegistries::get_mappings(protocol).map(Arc::unwrap_or_clone) else { return };
    let vanilla = get_bedrock_item_definitions(protocol);
    let mut next_id = vanilla.iter().map(|item| item.id).max().unwrap_or(0) + 1;
    let mut creative = CreativeMenu {
        groups: mappings.creative_item_groups().to_vec(),
        items: mappings.creative_items().to_vec(),
    };

    add_items(protocol, &mut next_id, custom_items, &mut mappings, &mut creative, is_first);
    add_non_vanilla_items(protocol, &mut next_id, custom_items, &mut mappings, &mut creative, is_first);
    let blocks = CustomBlockRegistryPopulator::registered_blocks();
    let overrides = CustomBlockRegistryPopulator::item_overrides();
    let block_items =
        add_blocks(protocol, next_id, &blocks, overrides, &mut mappings, &mut creative);
    mappings.set_custom_block_items(block_items);

    mappings.set_creative_content(creative.groups, creative.items);
    ItemRegistries::items().register(protocol, Arc::new(mappings));
}

/// Ported from: the custom items of `ItemRegistryPopulator.populate`
fn add_items(
    protocol: i32,
    next_id: &mut i32,
    custom_items: &CustomItemRegistry,
    mappings: &mut ItemMappings,
    creative: &mut CreativeMenu,
    is_first: bool,
) {
    let definitions = custom_items.definitions();
    let definitions = definitions.into_iter().filter_map(|(java_identifier, definitions)| {
        Some((mappings.get_by_identifier(&java_identifier.to_string())?, definitions))
    });
    let mut definitions: Vec<_> = definitions.collect();
    // This is also the order of the creative inventory
    definitions.sort_unstable_by_key(|(mapping, _)| mapping.java_id);

    let mut added = HashMap::new();
    for (mapping, definitions) in definitions {
        let mut items = CustomItems::default();
        for definition in definitions {
            let runtime_id = *next_id;
            *next_id += 1;
            let identifier = definition.bedrock_identifier();
            let context =
                match CustomItemContext::new(definition.clone(), mapping, runtime_id, protocol) {
                    Ok(context) => context,
                    Err(error) => {
                        if is_first {
                            tracing::error!(
                                "Not registering custom item (bedrock identifier={identifier})! \
                                 {error}"
                            );
                        }
                        continue;
                    }
                };
            if is_first {
                warn_about_stack_size(&context);
            }
            creative.add_custom_item(&context);
            items.insert(GeyserCustomMappingData { definition, runtime_id });
        }
        added.insert(mapping.java_id, items);
    }
    mappings.set_custom_items(added);
}

/// Items that vanilla Java doesn't have. They aren't shown for another item, so they have a mapping
/// of their own.
///
/// Ported from: `CustomItemRegistryPopulator.registerCustomItem` and the non-vanilla items of
/// `ItemRegistryPopulator.populate`
fn add_non_vanilla_items(
    protocol: i32,
    next_id: &mut i32,
    custom_items: &CustomItemRegistry,
    mappings: &mut ItemMappings,
    creative: &mut CreativeMenu,
    is_first: bool,
) {
    let mut definitions: Vec<_> =
        custom_items.non_vanilla_definitions().into_values().flatten().collect();
    // This is also the order of the creative inventory
    definitions.sort_unstable_by_key(|definition| definition.java_id());

    for definition in definitions {
        let runtime_id = *next_id;
        *next_id += 1;
        let (identifier, java_id) = (definition.identifier().to_string(), definition.java_id());
        let context = match CustomItemContext::non_vanilla(definition.clone(), runtime_id, protocol) {
            Ok(context) => context,
            Err(error) => {
                if is_first {
                    tracing::error!(
                        "Not registering non-vanilla custom item (identifier={identifier})! {error}"
                    );
                }
                continue;
            }
        };
        if is_first {
            warn_about_stack_size(&context);
        }
        creative.add_custom_item(&context);

        let mapping = ItemMapping {
            java_id,
            bedrock_runtime_id: runtime_id,
            bedrock_identifier: definition.bedrock_identifier().to_string(),
            vanilla_bedrock_identifier: definition.bedrock_identifier().to_string(),
            java_identifier: identifier.clone(),
            is_block: false,
            is_entity_placer: false,
            bedrock_block_runtime_id: None,
            default_block_state_id: 0,
            bedrock_data: 0,
            translation_string: definition.translation_string().map(str::to_string),
        };
        let resolvable_components = resolvable_components(definition.components());
        NonVanillaItem { identifier, java_id, components: context.components, resolvable_components }
            .register();
        mappings.add_non_vanilla_item(definition, mapping);
    }
}

fn warn_about_stack_size(context: &CustomItemContext) {
    let stack_size = context.number(DataComponentType::MaxStackSize).unwrap_or(0);
    if stack_size > BEDROCK_MAX_STACK_SIZE {
        let identifier = context.definition.bedrock_identifier();
        tracing::warn!(
            "Bedrock doesn't support stack sizes above {BEDROCK_MAX_STACK_SIZE}! Custom item \
             {identifier} with stack size {stack_size} will be clamped to {BEDROCK_MAX_STACK_SIZE}!"
        );
    }
}

fn add_blocks(
    protocol: i32,
    mut next_id: i32,
    blocks: &[Arc<dyn CustomBlockData>],
    overrides: BTreeMap<String, Arc<dyn CustomBlockData>>,
    mappings: &mut ItemMappings,
    creative: &mut CreativeMenu,
) -> CustomBlockItems {
    let block_mappings = BlockRegistries::blocks().get(protocol);
    let default_block = |block: &dyn CustomBlockData| {
        let state = BlockRegistryPopulator::custom_state_properties_string(block.default_block_state());
        block_mappings.as_ref()?.custom_state_id(block.identifier(), &state).map(|id| id as i32)
    };
    let mut block_items = CustomBlockItems::default();

    for (java_identifier, block) in overrides {
        let identifier = block.identifier().to_string();
        block_items.overrides.insert(java_identifier.clone(), identifier.clone());
        if !block.included_in_creative_inventory() {
            continue;
        }
        let Some(mapping) = mappings.get_by_identifier(&java_identifier) else { continue };
        let Some(block_runtime_id) = default_block(block.as_ref()) else { continue };
        if !mapping.is_block {
            continue;
        }
        let mut mapping = mapping.clone();
        // It takes the place of the vanilla block in the creative inventory
        let vanilla = creative.items.iter().position(|entry| {
            entry.item.runtime_id == mapping.bedrock_runtime_id
                && entry.item.damage == 0
                && mapping.bedrock_block_runtime_id.is_none_or(|id| id == entry.item.block_runtime_id)
        });
        mapping.bedrock_block_runtime_id = Some(block_runtime_id);
        if let Some(index) = vanilla {
            mapping.bedrock_runtime_id = next_id;
            mapping.bedrock_identifier = identifier.clone();
            // This is what Java does too
            mapping.bedrock_data = next_id;
            let category = creative_category(block.creative_category());
            creative.replace(index, next_id, block_runtime_id, category, block.creative_group());
            let definition = ItemDefinition {
                identifier: identifier.clone(),
                runtime_id: next_id as i16,
                version: ItemVersion::DataDriven,
                component_based: true,
                component_data: to_network_nbt(&Default::default()),
            };
            block_items.items.insert(identifier, CustomBlockItem { definition, block_runtime_id });
            next_id += 1;
        }
        mappings.add(mapping);
    }

    let skulls = BlockRegistries::sorted_custom_skulls();
    for block in blocks {
        let identifier = block.identifier();
        // The item of a block that vanilla doesn't have is one of the non-vanilla items
        if block_items.items.contains_key(identifier) || block.as_non_vanilla().is_some() {
            continue;
        }
        // Bedrock only renders the icon of a block item once it has loaded that block. Heads would
        // look like the vanilla one until then, but as custom items they have their own icon.
        let skull = skulls
            .iter()
            .any(|skull| skull.identifier() == identifier)
            .then(|| skull_item(identifier, next_id, protocol, mappings))
            .and_then(|item| {
                item.inspect_err(|error| {
                    tracing::error!("Failed to register the item form of custom skull {identifier}: {error}");
                })
                .ok()
            });
        let block_runtime_id = default_block(block.as_ref());
        if let (Some(id), true) = (block_runtime_id, block.included_in_creative_inventory()) {
            creative.add(next_id, id, creative_category(block.creative_category()), block.creative_group());
        }
        let item = match skull {
            Some(definition) => CustomBlockItem { definition, block_runtime_id: 0 },
            None => CustomBlockItem {
                definition: ItemDefinition {
                    identifier: identifier.to_string(),
                    runtime_id: next_id as i16,
                    version: ItemVersion::None,
                    ..Default::default()
                },
                block_runtime_id: block_runtime_id.unwrap_or(0),
            },
        };
        block_items.items.insert(identifier.to_string(), item);
        next_id += 1;
    }
    block_items
}

/// Ported from: `ItemRegistryPopulator.registerSkullItem`
fn skull_item(
    identifier: &str,
    runtime_id: i32,
    protocol: i32,
    mappings: &ItemMappings,
) -> Result<ItemDefinition, String> {
    let bedrock_identifier = Identifier::parse(identifier).map_err(|error| error.to_string())?;
    let head = Identifier::parse(PLAYER_HEAD).map_err(|error| error.to_string())?;
    let mut options = Box::new(GeyserCustomItemBedrockOptionsBuilder::default());
    options.creative_category(CreativeCategory::Equipment);
    let mut builder = GeyserCustomItemDefinitionBuilder::new(bedrock_identifier.clone(), head);
    builder.geyser_component(&block_placer(), GeyserBlockPlacer::new(bedrock_identifier, true))?;
    builder.display_name("item.player_head.name".to_string());
    builder.bedrock_options(options)?;
    let definition = Box::new(builder).build().map_err(|error| error.to_string())?;

    let mapping = mappings.get_by_identifier(PLAYER_HEAD).ok_or("There are no player heads")?;
    Ok(CustomItemContext::new(definition, mapping, runtime_id, protocol)?.item_definition())
}

struct CreativeMenu {
    groups: Vec<CreativeItemGroup>,
    items: Vec<CreativeItemData>,
}

impl CreativeMenu {
    fn add_custom_item(&mut self, context: &CustomItemContext) {
        let options = context.definition.bedrock_options();
        if options.creative_category() != CreativeCategory::None {
            let category = creative_category(Some(options.creative_category()));
            self.add(context.runtime_id, 0, category, options.creative_group());
        }
    }

    fn add(&mut self, item: i32, block: i32, category: CreativeItemCategory, group: Option<&str>) {
        let net_id = self.items.last().map_or(0, |last| last.net_id) + 1;
        let group = self.group(category, group);
        self.items.push(entry(item, block, net_id, group));
    }

    fn replace(
        &mut self,
        index: usize,
        item: i32,
        block: i32,
        category: CreativeItemCategory,
        group: Option<&str>,
    ) {
        let group = self.group(category, group);
        self.items[index] = entry(item, block, self.items[index].net_id, group);
    }

    /// The group with this name, otherwise the last one of the category
    ///
    /// Ported from: `ItemRegistryPopulator.getCreativeIndex`
    fn group(&mut self, category: CreativeItemCategory, name: Option<&str>) -> u32 {
        let named = name
            .filter(|name| !name.is_empty())
            .and_then(|name| self.groups.iter().rposition(|group| group.name == name));
        let index = named
            .or_else(|| self.groups.iter().rposition(|group| group.category == category))
            .unwrap_or_else(|| {
                // Only added when it's needed, as a group without items crashes the client
                self.groups.push(CreativeItemGroup::new(category, "", ItemData::air()));
                self.groups.len() - 1
            });
        index as u32
    }
}

fn entry(item: i32, block: i32, net_id: u32, group: u32) -> CreativeItemData {
    let item =
        ItemData { block_runtime_id: block, net_id: net_id as i32, ..ItemData::new(item, 1, 0) };
    CreativeItemData::with_group(item, net_id, group)
}

fn creative_category(category: Option<CreativeCategory>) -> CreativeItemCategory {
    match category {
        Some(CreativeCategory::All) => CreativeItemCategory::All,
        Some(CreativeCategory::Construction) => CreativeItemCategory::Construction,
        Some(CreativeCategory::Nature) => CreativeItemCategory::Nature,
        Some(CreativeCategory::Equipment) => CreativeItemCategory::Equipment,
        Some(CreativeCategory::Items) => CreativeItemCategory::Items,
        Some(CreativeCategory::ItemCommandOnly) => CreativeItemCategory::ItemCommandOnly,
        Some(CreativeCategory::None) | None => CreativeItemCategory::Undefined,
    }
}

/// The items of the default Bedrock version, with the custom ones of these mappings files
#[cfg(test)]
pub(crate) fn mappings_with(files: &[serde_json::Value], protocol: i32) -> ItemMappings {
    let directory = tempfile::tempdir().unwrap();
    for (index, file) in files.iter().enumerate() {
        std::fs::write(directory.path().join(format!("{index}.json")), file.to_string()).unwrap();
    }
    let registry = Arc::new(CustomItemRegistry::default());
    registry.load(directory.path(), &crate::event::GeyserEventBus::new());
    mappings_with_items_of(&registry, protocol)
}

#[cfg(test)]
pub(crate) fn mappings_with_items_of(registry: &CustomItemRegistry, protocol: i32) -> ItemMappings {
    crate::registry::Registries::load();
    let mappings = ItemRegistries::get_mappings(crate::registry::DEFAULT_BEDROCK_PROTOCOL);
    let mut mappings = Arc::unwrap_or_clone(mappings.unwrap());
    let mut creative = CreativeMenu {
        groups: mappings.creative_item_groups().to_vec(),
        items: mappings.creative_items().to_vec(),
    };
    let mut next_id = 20_000;
    add_items(protocol, &mut next_id, registry, &mut mappings, &mut creative, true);
    add_non_vanilla_items(protocol, &mut next_id, registry, &mut mappings, &mut creative, true);
    mappings.set_creative_content(creative.groups, creative.items);
    mappings
}

#[cfg(test)]
mod tests {
    use geyserite_api::event::lifecycle::CustomItemDefinitionRegistrar;
    use geyserite_api::item::custom::v2::add_component;
    use geyserite_api::item::custom::v2::component::java;
    use geyserite_api::util::Holders;
    use geyserite_api::{
        CustomItemBedrockOptionsBuilder, CustomItemDefinitionBuilder, Identifier,
        NonVanillaCustomItemDefinitionBuilder,
    };
    use geyserite_protocol_java::data::component::{ProfileProperty, ResolvableProfile};
    use geyserite_protocol_java::data::{DataComponentType, DataComponentValue, DataComponents, HolderSet};

    use super::*;
    use crate::inventory::GeyserItemStack;
    use crate::level::block::geyser_custom_block_data::CreativeCategory as BlockCategory;
    use crate::item::custom_v2::GeyserNonVanillaCustomItemDefinitionBuilder;
    use crate::level::block::{GeyserCustomBlockData, GeyserCustomBlockDataBuilder};
    use crate::registry::custom_types::CustomSkull;
    use crate::registry::{BlockMappings, DEFAULT_BEDROCK_PROTOCOL};
    use crate::session::GeyserSession;
    use crate::translator::item::{BedrockItemData, ItemTranslator};
    use crate::util::nbt_map::NbtMapExt;

    fn head(skin_hash: &str) -> DataComponents {
        use base64::Engine;
        let textures = format!(
            r#"{{"textures":{{"SKIN":{{"url":"http://textures.minecraft.net/texture/{skin_hash}"}}}}}}"#
        );
        let profile = ResolvableProfile {
            name: Some("Alex".to_string()),
            properties: vec![ProfileProperty {
                name: "textures".to_string(),
                value: base64::engine::general_purpose::STANDARD.encode(textures),
                signature: None,
            }],
            ..Default::default()
        };
        let mut components = DataComponents::new();
        components.put(DataComponentType::Profile, DataComponentValue::Profile(profile));
        components
    }

    #[test]
    fn custom_items_are_in_the_creative_menu() {
        let item = |name: &str, category: &str, group: Option<&str>| {
            let mut options = serde_json::json!({ "creative_category": category });
            if let Some(group) = group {
                options["creative_group"] = group.into();
            }
            serde_json::json!({
                "bedrock_identifier": name, "model": name, "bedrock_options": options
            })
        };
        let sword = item("sword", "equipment", Some("itemGroup.name.sword"));
        let hidden = item("hidden", "none", None);
        let mut invalid = item("invalid", "items", None);
        invalid["components"] = serde_json::json!({ "max_stack_size": 2, "max_damage": 5 });
        let everywhere = item("everywhere", "all", Some("my_group"));
        let file = serde_json::json!({
            "format_version": 2,
            "items": {
                "minecraft:diamond_sword": [sword],
                "minecraft:stick": [invalid, hidden, everywhere],
            }
        });
        let mappings = mappings_with(&[file], DEFAULT_BEDROCK_PROTOCOL);
        let entries = mappings.creative_items();
        let custom = entries.iter().filter(|entry| entry.item.runtime_id >= 20_000).map(|entry| {
            let group = &mappings.creative_item_groups()[entry.group_id as usize];
            (entry.item.runtime_id, group.category, group.name.clone())
        });
        // In the order of the Java items. The invalid one has an id too.
        let id = |name: &str| {
            let definitions = mappings.custom_item_definitions(DEFAULT_BEDROCK_PROTOCOL);
            let mut definitions = definitions.filter(|item| item.identifier.ends_with(name));
            definitions.next().map(|item| i32::from(item.runtime_id))
        };
        assert_eq!(id("invalid"), None);
        let expected = [
            (
                id("sword").unwrap(),
                CreativeItemCategory::Equipment,
                "itemGroup.name.sword".to_string(),
            ),
            // Only the groups of Bedrock exist
            (id("everywhere").unwrap(), CreativeItemCategory::All, String::new()),
        ];
        assert_eq!(custom.collect::<Vec<_>>(), expected);
        let mut ids = ["sword", "hidden", "everywhere"].map(|name| id(name).unwrap());
        ids.sort_unstable();
        assert_eq!((ids[0], ids[2]), (20_000, 20_003));
    }

    #[tokio::test]
    async fn items_of_mods_are_shown_and_known_to_the_java_server() {
        use crate::level::block::java_block::{register_mod_blocks, MOD_CRATE_ID};

        const PICKAXE: i32 = 7000;
        const COIN: i32 = 7003;
        let first_state = register_mod_blocks();
        let registry = CustomItemRegistry::default();
        let id = |identifier: &str| Identifier::parse(identifier).unwrap();
        let options = |category, group: &str| {
            let mut options = GeyserCustomItemBedrockOptionsBuilder::default();
            options.creative_category(category).creative_group(Some(group.to_string()));
            Box::new(options)
        };

        let new = |java: &str, bedrock: &str, java_id| {
            GeyserNonVanillaCustomItemDefinitionBuilder::new(id(java), id(bedrock), java_id)
        };
        // Added first, but the items are in the order of their Java IDs
        let mut coin = new("mymod:coin", "mypack:coin", COIN);
        coin.translation_string(Some("item.mymod.coin".to_string()));
        coin.bedrock_options(options(CreativeCategory::Items, "nothing")).unwrap();
        add_component(&mut coin, &java::max_stack_size(), 16).unwrap();
        registry.register_non_vanilla(Box::new(coin).build_non_vanilla().unwrap()).unwrap();

        let mut broken = new("mymod:broken", "mymod:broken", COIN + 1);
        add_component(&mut broken, &java::max_stack_size(), 2).unwrap();
        add_component(&mut broken, &java::max_damage(), 5).unwrap();
        registry.register_non_vanilla(Box::new(broken).build_non_vanilla().unwrap()).unwrap();

        let mut pickaxe = new("mymod:pickaxe", "mymod:pickaxe", PICKAXE);
        pickaxe.bedrock_options(options(CreativeCategory::Equipment, "itemGroup.name.pickaxe")).unwrap();
        add_component(&mut pickaxe, &java::max_damage(), 100).unwrap();
        let cooldown = java::JavaUseCooldown::new(2.0, None).unwrap();
        add_component(&mut pickaxe, &java::use_cooldown(), cooldown).unwrap();
        let ingots = Holders::of_many([id("minecraft:stone"), id("minecraft:granite")]).unwrap();
        add_component(&mut pickaxe, &java::repairable(), java::JavaRepairable { items: ingots }).unwrap();
        let rule = |blocks, speed| java::JavaToolRule { blocks, speed };
        let tool = java::JavaTool {
            rules: vec![
                rule(Holders::of(id("mymod:crate")), 7.0),
                rule(Holders::of_tag(id("minecraft:mineable/pickaxe")), 5.0),
            ],
            default_mining_speed: 1.5,
            can_destroy_blocks_in_creative: false,
        };
        add_component(&mut pickaxe, &java::tool(), tool).unwrap();
        registry.register_non_vanilla(Box::new(pickaxe).build_non_vanilla().unwrap()).unwrap();

        let mappings = mappings_with_items_of(&registry, DEFAULT_BEDROCK_PROTOCOL);
        assert!(mappings.is_non_vanilla(PICKAXE) && !mappings.is_non_vanilla(1));
        assert!(mappings.get_mapping(COIN + 1).is_none());

        // In the creative menu
        let groups = mappings.creative_item_groups();
        let shown = mappings.creative_items().iter().filter(|it| it.item.runtime_id >= 20_000);
        let shown = shown.map(|it| {
            let group = &groups[it.group_id as usize];
            (it.item.runtime_id, it.item.count, group.category, group.name.as_str())
        });
        assert_eq!(
            shown.collect::<Vec<_>>(),
            [
                (20_000, 1, CreativeItemCategory::Equipment, "itemGroup.name.pickaxe"),
                (20_001, 1, CreativeItemCategory::Items, ""),
            ]
        );

        // What the client is told while joining
        let mut definitions: Vec<_> =
            mappings.custom_item_definitions(DEFAULT_BEDROCK_PROTOCOL).collect();
        definitions.sort_unstable_by_key(|item| item.runtime_id);
        let names = definitions.iter().map(|it| (it.identifier.as_str(), it.runtime_id));
        assert_eq!(names.collect::<Vec<_>>(), [("mymod:pickaxe", 20_000), ("mypack:coin", 20_001)]);
        assert!(definitions.iter().all(|it| it.component_based));
        let has = |index: usize, text: &str| {
            let data = &definitions[index].component_data;
            data.windows(text.len()).any(|part| part == text.as_bytes())
        };
        // Without a group the cooldown is the one of the Java item
        assert!(has(0, "minecraft:cooldown") && has(0, "mymod:pickaxe"));
        assert!(has(0, "minecraft:durability") && !has(1, "minecraft:durability"));
        assert!(has(1, "minecraft:max_stack_size") && !has(1, "mymod:coin"));

        let mut session = GeyserSession::for_test().await;
        session.set_item_mappings(mappings);
        // Sessions with the same registries share the components, and others were here before the mod
        session.java_registry_cache().set_for_test(&[("minecraft:jukebox_song", &[("mymod:song", None)])]);
        session.component_cache().write().resolve_components(&session.java_registries());

        // To the client and back
        let translate = |item: &GeyserItemStack| ItemTranslator::translate_to_bedrock(&session, item);
        let coins = translate(&GeyserItemStack::new(COIN, 5));
        assert_eq!((coins.identifier.as_str(), coins.runtime_id, coins.count), ("mypack:coin", 20_001, 5));
        let nbt = coins.nbt.expect("the name Java gives it");
        let contains = |nbt: &[u8], text: &str| String::from_utf8_lossy(nbt).contains(text);
        assert!(contains(&nbt, "item.mymod.coin") && !contains(&nbt, "GeyserHash"));
        // The name of this one is in the definition. As in Java, items with components that depend
        // on the server always have a hash.
        let pickaxe = GeyserItemStack::new(PICKAXE, 1);
        let nbt = translate(&pickaxe).nbt.unwrap();
        assert!(contains(&nbt, "GeyserHash") && !contains(&nbt, "Name"));
        let clicked = ItemData::new(20_001, 3, 0);
        let clicked = ItemTranslator::item_data_to_java(&session, &clicked);
        assert_eq!((clicked.java_id(), clicked.amount()), (COIN, 3));

        // The parts that depend on the registries of the server
        let cache = session.component_cache().read();
        let components = pickaxe.gather_components("mymod:pickaxe", &cache);
        assert_eq!(
            components.get(DataComponentType::MaxDamage),
            Some(&DataComponentValue::Int(100))
        );
        assert_eq!(
            components.get(DataComponentType::Repairable),
            Some(&DataComponentValue::HolderSet(HolderSet::Direct(vec![1, 2])))
        );
        let Some(DataComponentValue::Tool(tool)) = components.get(DataComponentType::Tool) else {
            panic!("no tool")
        };
        let rules: Vec<_> = tool.rules.iter().map(|rule| (rule.blocks.clone(), rule.speed)).collect();
        let tag = "minecraft:mineable/pickaxe".to_string();
        assert_eq!(
            rules,
            [
                (HolderSet::Direct(vec![MOD_CRATE_ID]), Some(7.0)),
                (HolderSet::Tag(tag), Some(5.0)),
            ]
        );
        assert_eq!((tool.default_mining_speed, tool.damage_per_block), (1.5, 0));
        drop(cache);

        // It mines the block of its rule faster than others
        let speed = |state: i32| {
            let block = crate::level::block::BlockState::from_java_id(state).block().unwrap();
            let progress = crate::util::block_utils::calculate_block_mining_progress_per_tick;
            progress(&session, block, &pickaxe) / progress(&session, block, &GeyserItemStack::new(COIN, 1))
        };
        assert!((speed(first_state + 1) - 7.0).abs() < 0.001);
    }

    #[test]
    fn blocks_of_mods_have_no_item_of_their_own() {
        crate::registry::Registries::load();
        let block = |builder: GeyserCustomBlockDataBuilder| -> Arc<dyn CustomBlockData> {
            builder.name("crate".to_string()).build().unwrap()
        };
        let blocks = [
            block(GeyserCustomBlockData::non_vanilla_builder("mymod")),
            block(GeyserCustomBlockData::builder()),
        ];
        const PROTOCOL: i32 = 912_346;
        let custom_states = HashMap::from([
            (("mymod:crate".to_string(), String::new()), 700),
            (("geyser_custom:crate".to_string(), String::new()), 701),
        ]);
        BlockRegistries::blocks()
            .register(PROTOCOL, Arc::new(BlockMappings { custom_states, ..Default::default() }));
        let mappings = ItemRegistries::get_mappings(DEFAULT_BEDROCK_PROTOCOL).unwrap();
        let mut mappings = Arc::unwrap_or_clone(mappings);
        let mut creative = CreativeMenu {
            groups: mappings.creative_item_groups().to_vec(),
            items: mappings.creative_items().to_vec(),
        };
        let items =
            add_blocks(PROTOCOL, 20_000, &blocks, BTreeMap::new(), &mut mappings, &mut creative);
        assert_eq!(items.items.keys().collect::<Vec<_>>(), ["geyser_custom:crate"]);
    }

    #[tokio::test]
    async fn custom_blocks_are_items() {
        const PROTOCOL: i32 = 912_345;
        const HASH: &str = "c0ffee01";
        crate::registry::Registries::load();
        let block = |name: &str, category| -> Arc<dyn CustomBlockData> {
            GeyserCustomBlockData::builder()
                .name(name.to_string())
                .included_in_creative_inventory(true)
                .creative_category(Some(category))
                .build()
                .unwrap()
        };
        let skull = Arc::new(CustomSkull::new(HASH).unwrap());
        BlockRegistries::custom_skulls().insert(HASH.to_string(), skull.clone());
        let (lamp, stone) = (block("lamp", BlockCategory::Items), block("stone", BlockCategory::Nature));
        let state = |block: &str, id| ((format!("geyser_custom:{block}"), String::new()), id);
        let custom_states = HashMap::from([state("lamp", 700), state("stone", 701)]);
        BlockRegistries::blocks()
            .register(PROTOCOL, Arc::new(BlockMappings { custom_states, ..Default::default() }));

        let mut mappings = Arc::unwrap_or_clone(ItemRegistries::get_mappings(DEFAULT_BEDROCK_PROTOCOL).unwrap());
        let vanilla_stone = mappings.get_by_identifier("minecraft:stone").unwrap().clone();
        let mut creative = CreativeMenu {
            groups: mappings.creative_item_groups().to_vec(),
            items: mappings.creative_items().to_vec(),
        };
        let (groups, count) = (creative.groups.clone(), creative.items.len());
        let blocks = [skull.block.clone() as Arc<dyn CustomBlockData>, lamp, stone.clone()];
        let overrides = BTreeMap::from([("minecraft:stone".to_string(), stone)]);
        let items = add_blocks(PROTOCOL, 20_000, &blocks, overrides, &mut mappings, &mut creative);
        mappings.set_custom_block_items(items);

        // A custom item for stone still places the vanilla one
        let identifier = |name| Identifier::parse(name).unwrap();
        let item = GeyserCustomItemDefinitionBuilder::new(identifier("a:b"), identifier("a:b"));
        let item = Box::new(item).build().unwrap();
        let mapping = mappings.get_by_identifier("minecraft:stone").unwrap();
        assert_eq!(mapping.bedrock_identifier, "geyser_custom:stone");
        let context = CustomItemContext::new(item, mapping, 30_000, PROTOCOL).unwrap();
        let definition = context.item_definition().component_data;
        let has = |text: &[u8]| definition.windows(text.len()).any(|part| part == text);
        assert!(has(b"minecraft:block_placer") && has(b"minecraft:stone"));
        assert!(!has(b"geyser_custom:stone"));

        // The stone took the place of the vanilla one, the lamp comes last
        let stone_entry = |runtime_id| {
            creative.items.iter().position(|entry| entry.item.runtime_id == runtime_id)
        };
        assert_eq!(creative.items.len(), count + 1);
        let replaced = &creative.items[stone_entry(20_000).unwrap()];
        assert_eq!(replaced.item.block_runtime_id, 701);
        assert_eq!(groups[replaced.group_id as usize].category, CreativeItemCategory::Nature);
        assert!(creative.items.iter().all(|entry| {
            entry.item.runtime_id != vanilla_stone.bedrock_runtime_id
                || Some(entry.item.block_runtime_id) != vanilla_stone.bedrock_block_runtime_id
        }));
        let last = creative.items.last().unwrap();
        assert_eq!((last.item.runtime_id, last.item.block_runtime_id), (20_002, 700));
        assert_eq!((last.net_id, last.item.net_id), (count as u32 + 1, count as i32 + 1));
        assert_eq!(groups[last.group_id as usize].category, CreativeItemCategory::Items);

        let definition = |block: &str| {
            let items = &mappings.custom_block_items().items;
            items[&format!("geyser_custom:{block}")].definition.clone()
        };
        assert_eq!(definition("lamp").version, ItemVersion::None);
        assert_eq!(definition("stone").version, ItemVersion::DataDriven);
        let skull_name = format!("player_skull_{HASH}");
        let skull_definition = definition(&skull_name);
        assert!(skull_definition.component_based);
        let has = |text: &str| {
            skull_definition.component_data.windows(text.len()).any(|part| part == text.as_bytes())
        };
        assert!(has("minecraft:block_placer") && has(skull.identifier()));
        assert!(has("minecraft:wearable") && has("slot.armor.head"));
        assert!(has("item.player_head.name"));
        // It has the icon of its block
        assert!(!has("minecraft:icon"));

        let mut session = GeyserSession::for_test().await;
        session.set_item_mappings(mappings);
        let id = |name| session.item_mappings().get_by_identifier(name).unwrap().java_id;
        let item = |name, components| GeyserItemStack::with_data_components(id(name), 2, components);
        let shown = |item: &GeyserItemStack| -> BedrockItemData {
            ItemTranslator::translate_to_bedrock(&session, item)
        };

        let custom_head = item(PLAYER_HEAD, head(HASH));
        let shown_head = shown(&custom_head);
        assert_eq!(shown_head.identifier, skull.identifier());
        assert_eq!(shown_head.runtime_id, i32::from(skull_definition.runtime_id));
        assert_eq!((shown_head.block_runtime_id, shown_head.count), (0, 2));
        let tag = ItemTranslator::item_tag(&session, &custom_head);
        assert_eq!(tag.string("Name"), skull.identifier());

        assert_eq!(shown(&item(PLAYER_HEAD, head("c0ffee02"))).identifier, PLAYER_HEAD);
        let shown_stone = shown(&item("minecraft:stone", DataComponents::new()));
        assert_eq!((shown_stone.runtime_id, shown_stone.block_runtime_id), (20_000, 701));
    }
}
