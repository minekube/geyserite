//! Which custom item is shown for a Java item
//!
//! Ported from: org/geysermc/geyser/translator/item/CustomItemTranslator.java
//! Ported from: org/geysermc/geyser/item/custom/GeyserItemPredicateContext.java

use std::sync::OnceLock;

use geyserite_api::{
    ChargeType, ChargedProjectile, Identifier, ItemPredicateContext, MinecraftPredicateContext,
    PredicateStrategy,
};
use geyserite_protocol_java::data::component::{
    CustomModelData, DataComponentType, DataComponents, TrimMaterialHolder,
};
use geyserite_protocol_java::packets::ItemStackJava;

use crate::inventory::GeyserItemStack;
use crate::item::GeyserCustomMappingData;
use crate::registry::java::JavaRegistries;
use crate::registry::populator::data_component_registry_populator::default_components_for_item;
use crate::registry::ItemMapping;
use crate::session::GeyserSession;
use crate::translator::inventory::bundle::calculate_bundle_weight;
use crate::translator::inventory::RequestInfo;

pub struct CustomItemTranslator;

impl CustomItemTranslator {
    /// The custom item that takes the place of an item with these gathered components
    pub fn get_custom_item<'a>(
        session: &'a GeyserSession,
        item: &GeyserItemStack,
        components: &DataComponents,
        mapping: &ItemMapping,
    ) -> Option<&'a GeyserCustomMappingData> {
        let custom_items = session.item_mappings().custom_items(mapping.java_id)?;
        let model = |components: &DataComponents| {
            Identifier::parse(components.get_string(DataComponentType::ItemModel)?).ok()
        };
        let mut items = custom_items.of_model(&model(components)?);
        if items.is_empty() && custom_items.contains_old_items {
            // Items of the first mappings format are for the vanilla model
            let defaults = default_components_for_item(&mapping.java_identifier)?;
            items = custom_items.of_model(&model(&defaults)?);
        }
        if items.is_empty() {
            return None;
        }

        let context = GeyserItemPredicateContext::new(session, item, components);
        items.iter().find(|item| {
            let predicates = item.definition.predicates();
            let mut results = predicates.iter().map(|predicate| predicate.test(&context));
            match item.definition.predicate_strategy() {
                // Without any predicate there is nothing that doesn't match
                PredicateStrategy::Or => predicates.is_empty() || results.any(|matches| matches),
                PredicateStrategy::And => results.all(|matches| matches),
            }
        })
    }
}

/// What the predicates of custom items can ask about an item
struct GeyserItemPredicateContext<'a> {
    session: &'a GeyserSession,
    components: &'a DataComponents,
    /// Those that the server took away from the item
    patch: Option<&'a DataComponents>,
    count: i32,
    dimension: Identifier,
    component_identifiers: OnceLock<Vec<Identifier>>,
    charged_projectiles: Vec<ChargedProjectile>,
    fishing_rod_cast: bool,
    bundle_fullness: OnceLock<f32>,
    trim_material: Option<Identifier>,
}

impl<'a> GeyserItemPredicateContext<'a> {
    fn new(
        session: &'a GeyserSession,
        item: &'a GeyserItemStack,
        components: &'a DataComponents,
    ) -> Self {
        let dimension = session.dimension().and_then(|dimension| Identifier::parse(&dimension).ok());
        let projectiles = components.get_item_stack_list(DataComponentType::ChargedProjectiles);
        let projectiles = projectiles.unwrap_or_default().iter().filter_map(|stack| {
            let mapping = session.item_mappings().get_mapping(stack.item_id);
            let is_rocket =
                mapping.is_some_and(|it| it.java_identifier == "minecraft:firework_rocket");
            let charge_type = if is_rocket { ChargeType::Rocket } else { ChargeType::Arrow };
            ChargedProjectile::new(charge_type, stack.count.try_into().ok()?).ok()
        });
        let trim_material = components.get_trim().and_then(|trim| match &trim.material {
            TrimMaterialHolder::RegistryId(id) => {
                let registries = session.java_registries();
                Identifier::parse(registries.registry(JavaRegistries::TRIM_MATERIAL).key(*id)?).ok()
            }
            TrimMaterialHolder::Custom(_) => None,
        });
        Self {
            session,
            components,
            patch: item.component_patch(),
            count: item.amount(),
            dimension: dimension
                .unwrap_or_else(|| Identifier::new("minecraft", "overworld").expect("is valid")),
            component_identifiers: OnceLock::new(),
            charged_projectiles: projectiles.collect(),
            fishing_rod_cast: session.has_fishing_rod_cast(),
            bundle_fullness: OnceLock::new(),
            trim_material,
        }
    }

    fn number(&self, component: DataComponentType) -> Option<i32> {
        self.components.get_int(component)
    }

    fn custom_model_data(&self) -> Option<&CustomModelData> {
        self.components.get_custom_model_data()
    }
}

impl MinecraftPredicateContext for GeyserItemPredicateContext<'_> {
    fn dimension(&self) -> &Identifier {
        &self.dimension
    }
}

impl ItemPredicateContext for GeyserItemPredicateContext<'_> {
    fn count(&self) -> i32 {
        self.count
    }

    fn max_stack_size(&self) -> i32 {
        self.number(DataComponentType::MaxStackSize).unwrap_or(64)
    }

    fn damage(&self) -> i32 {
        self.number(DataComponentType::Damage).unwrap_or(0)
    }

    fn max_damage(&self) -> i32 {
        self.number(DataComponentType::MaxDamage).unwrap_or(0)
    }

    fn has_fishing_rod_cast(&self) -> bool {
        self.fishing_rod_cast
    }

    fn unbreakable(&self) -> bool {
        self.components.contains(DataComponentType::Unbreakable)
    }

    fn bundle_fullness(&self) -> f32 {
        *self.bundle_fullness.get_or_init(|| {
            let contents = self.components.get_item_stack_list(DataComponentType::BundleContents);
            let items = contents.unwrap_or_default().iter().map(|item| {
                self.session.item_from_java(&ItemStackJava {
                    item_id: item.item_id,
                    count: item.count,
                    data_components: item.data_components.clone(),
                })
            });
            let max_stack_size = |item: &GeyserItemStack| self.session.max_stack_size(item);
            calculate_bundle_weight(&items.collect::<Vec<_>>(), &max_stack_size).to_f32()
        })
    }

    fn trim_material(&self) -> Option<&Identifier> {
        self.trim_material.as_ref()
    }

    fn charged_projectiles(&self) -> &[ChargedProjectile] {
        &self.charged_projectiles
    }

    /// Like in Java, this also has the components that the server took away
    fn components(&self) -> &[Identifier] {
        self.component_identifiers.get_or_init(|| {
            let removed = self.patch.into_iter().flat_map(DataComponents::removed_types);
            let types = self.components.component_types().chain(removed);
            types.filter_map(|component| Identifier::parse(component.key()).ok()).collect()
        })
    }

    fn custom_model_data_flag(&self, index: usize) -> bool {
        self.custom_model_data().and_then(|data| data.bools.get(index)).copied().unwrap_or(false)
    }

    fn custom_model_data_string(&self, index: usize) -> Option<&str> {
        self.custom_model_data().and_then(|data| data.strings.get(index)).map(String::as_str)
    }

    fn custom_model_data_float(&self, index: usize) -> f32 {
        self.custom_model_data().and_then(|data| data.floats.get(index)).copied().unwrap_or(0.0)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use geyserite_protocol_java::data::component::{
        BeehiveOccupant, DataComponentValue, ItemStackTemplate, TypedEntityData,
    };
    use serde_json::json;

    use super::*;
    use crate::registry::populator::custom_content::mappings_with;
    use crate::registry::DEFAULT_BEDROCK_PROTOCOL;
    use crate::translator::item::ItemTranslator;
    use crate::util::nbt_map::NbtMapExt;

    async fn session_with(files: &[serde_json::Value]) -> GeyserSession {
        let mut session = GeyserSession::for_test().await;
        session.set_item_mappings(mappings_with(files, DEFAULT_BEDROCK_PROTOCOL));
        session
    }

    fn stack(session: &GeyserSession, item: &str, components: DataComponents) -> GeyserItemStack {
        let java_id = session.item_mappings().get_by_identifier(item).unwrap().java_id;
        GeyserItemStack::with_data_components(java_id, 1, components)
    }

    /// The Bedrock item that is shown for a Java item
    fn shown(session: &GeyserSession, item: &str, components: DataComponents) -> String {
        ItemTranslator::translate_to_bedrock(session, &stack(session, item, components)).identifier
    }

    fn model(model: &str) -> DataComponents {
        let mut components = DataComponents::new();
        let model = DataComponentValue::String(model.to_string());
        components.put(DataComponentType::ItemModel, model);
        components
    }

    fn model_data(floats: Vec<f32>) -> DataComponents {
        let mut components = DataComponents::new();
        let data = CustomModelData { floats, ..Default::default() };
        components
            .put(DataComponentType::CustomModelData, DataComponentValue::CustomModelData(Box::new(data)));
        components
    }

    /// As in the documentation of the first format
    #[tokio::test]
    async fn items_of_the_first_format_are_shown() {
        let file = json!({
            "format_version": 1,
            "items": {
                "minecraft:stick": [
                    { "name": "wand", "icon": "wand", "custom_model_data": 1 },
                    { "name": "staff", "icon": "staff", "custom_model_data": 10 }
                ],
                "minecraft:iron_sword": [
                    { "name": "old_sword", "damage_predicate": 1 },
                    { "name": "new_sword", "unbreakable": true }
                ]
            }
        });
        let session = session_with(&[file]).await;
        let stick = |data: f32| shown(&session, "minecraft:stick", model_data(vec![data]));
        assert_eq!(stick(0.0), "minecraft:stick");
        assert_eq!(stick(1.0), "geyser_custom:wand");
        assert_eq!(stick(9.5), "geyser_custom:wand");
        assert_eq!(stick(200.0), "geyser_custom:staff");
        // Servers can also give it another model
        let mut other_model = model_data(vec![10.0]);
        model("my_pack:staff").apply_patch_to(&mut other_model);
        assert_eq!(shown(&session, "minecraft:stick", other_model), "geyser_custom:staff");

        let mut damaged = DataComponents::new();
        let sword = |components: &DataComponents| {
            shown(&session, "minecraft:iron_sword", components.clone())
        };
        assert_eq!(sword(&damaged), "minecraft:iron_sword");
        // This is a whole number in the first format, so only 1 is of any use: the item is broken
        damaged.set_damage(249);
        assert_eq!(sword(&damaged), "minecraft:iron_sword");
        damaged.set_damage(250);
        assert_eq!(sword(&damaged), "geyser_custom:old_sword");
        let mut unbreakable = DataComponents::new();
        unbreakable.put(DataComponentType::Unbreakable, DataComponentValue::Unit);
        assert_eq!(sword(&unbreakable), "geyser_custom:new_sword");
    }

    /// Java keeps a removed component without a value, which counts in some places
    #[tokio::test]
    async fn components_that_the_server_removed_count() {
        let pickaxe = "minecraft:iron_pickaxe";
        let file = json!({
            "format_version": 1,
            "items": { pickaxe: [{ "name": "drill", "custom_model_data": 1 }] }
        });
        let session = session_with(&[file]).await;
        let translations = r#"{"item.components": "%s component(s)"}"#;
        crate::text::MinecraftLocale::load_locale_from_string("xx_components", translations).unwrap();
        session.set_language_for_test("xx_components");
        session.set_advanced_tooltips(true);
        let item = |removed: &[DataComponentType]| {
            let mut components = model_data(vec![1.0]);
            removed.iter().for_each(|component| components.mark_removed(*component));
            stack(&session, pickaxe, components)
        };
        assert!(ItemTranslator::has_custom_tool(&session, &item(&[])));
        assert!(ItemTranslator::has_custom_tool(&session, &item(&[DataComponentType::Tool])));

        let count = |removed: &[DataComponentType]| {
            let nbt = ItemTranslator::translate_to_bedrock(&session, &item(removed)).nbt.unwrap();
            let nbtx::Value::Compound(tag) = nbtx::from_le_bytes(&mut nbt.as_slice()).unwrap() else {
                panic!("no compound")
            };
            let Some(nbtx::Value::List(lore)) = tag.compound("display").unwrap().get("Lore") else {
                panic!("no lore: {tag:?}")
            };
            let line = format!("{:?}", lore.last().unwrap());
            line.chars().filter(char::is_ascii_digit).collect::<String>()
        };
        assert_eq!(count(&[]), count(&[DataComponentType::Tool]));
        assert_ne!(count(&[]), count(&[DataComponentType::Glider]), "it had none");
    }

    /// As in the documentation of the second format
    #[tokio::test]
    async fn items_of_the_second_format_are_shown() {
        let range = |name: &str, threshold: i32| {
            json!({
                "type": "definition",
                "bedrock_identifier": name,
                "predicate": {
                    "type": "range_dispatch",
                    "property": "custom_model_data",
                    "threshold": threshold
                }
            })
        };
        let file = json!({
            "format_version": 2,
            "items": {
                "minecraft:stick": [
                    {
                        "type": "group",
                        "model": "my_pack:wand",
                        "definitions": [
                            range("my_pack:wand_1", 1),
                            range("my_pack:wand_20", 20),
                            range("my_pack:wand_3", 3)
                        ]
                    },
                    {
                        "bedrock_identifier": "my_pack:always",
                        "model": "my_pack:always",
                        "predicate_strategy": "or"
                    },
                    {
                        "bedrock_identifier": "my_pack:nether",
                        "model": "my_pack:dimension",
                        "predicate": { "type": "match", "property": "context_dimension", "value": "the_nether" }
                    },
                    {
                        "bedrock_identifier": "my_pack:food",
                        "model": "my_pack:component",
                        "predicate": { "type": "condition", "property": "has_component", "component": "food" }
                    }
                ]
            }
        });
        let session = session_with(&[file]).await;
        let stick = |components| shown(&session, "minecraft:stick", components);
        let wand = |data| {
            let mut components = model("my_pack:wand");
            model_data(vec![data]).apply_patch_to(&mut components);
            stick(components)
        };
        assert_eq!(wand(0.0), "minecraft:stick");
        assert_eq!(wand(2.0), "my_pack:wand_1");
        assert_eq!(wand(19.0), "my_pack:wand_3");
        assert_eq!(wand(20.0), "my_pack:wand_20");
        // Unlike the first format, the second one needs the right model
        assert_eq!(stick(model_data(vec![20.0])), "minecraft:stick");
        assert_eq!(stick(model("my_pack:always")), "my_pack:always");
        assert_eq!(stick(model("my_pack:dimension")), "minecraft:stick");

        let mut food = model("my_pack:component");
        assert_eq!(stick(food.clone()), "minecraft:stick");
        // This also counts if the server took it away
        food.mark_removed(DataComponentType::Food);
        assert_eq!(stick(food), "my_pack:food");
    }

    #[tokio::test]
    async fn bundles_are_shown_by_how_full_they_are() {
        let level = |name: &str, threshold: f32| {
            json!({
                "type": "definition",
                "bedrock_identifier": name,
                "predicate": {
                    "type": "range_dispatch",
                    "property": "bundle_fullness",
                    "threshold": threshold
                }
            })
        };
        let definitions = [level("my_pack:half", 0.5), level("my_pack:full", 1.0)];
        let group = json!({ "type": "group", "model": "my_pack:bag", "definitions": definitions });
        let file = json!({ "format_version": 2, "items": { "minecraft:bundle": [group] } });
        let session = session_with(&[file]).await;
        let bundle = |item: &str, count, data_components| {
            let item_id = session.item_mappings().get_by_identifier(item).unwrap().java_id;
            let contents = vec![ItemStackTemplate { item_id, count, data_components }];
            let mut components = model("my_pack:bag");
            let contents = DataComponentValue::ItemStackList(contents);
            components.put(DataComponentType::BundleContents, contents);
            shown(&session, "minecraft:bundle", components)
        };
        let none = DataComponents::new;
        assert_eq!(bundle("minecraft:stone", 31, none()), "minecraft:bundle");
        assert_eq!(bundle("minecraft:stone", 32, none()), "my_pack:half");
        assert_eq!(bundle("minecraft:egg", 16, none()), "my_pack:full");

        // A nest with bees fills it
        let mut bees = DataComponents::new();
        let entity_data = TypedEntityData { type_id: 0, tag: (&nbtx::Value::Compound(HashMap::new())).into() };
        let bee = BeehiveOccupant { entity_data, ticks_in_hive: 0, min_ticks_in_hive: 0 };
        bees.put(DataComponentType::Bees, DataComponentValue::Bees(vec![bee]));
        assert_eq!(bundle("minecraft:bee_nest", 1, none()), "minecraft:bundle");
        assert_eq!(bundle("minecraft:bee_nest", 1, bees), "my_pack:full");

        // Nonsense of a server doesn't stop the session
        for size in [0, -1, i32::MIN, i32::MAX] {
            let mut components = DataComponents::new();
            components.put(DataComponentType::MaxStackSize, DataComponentValue::Int(size));
            for count in [i32::MIN, 0, 1, i32::MAX] {
                bundle("minecraft:stone", count, components.clone());
            }
        }
    }

    #[tokio::test]
    async fn shulker_boxes_show_custom_items() {
        let wand = json!({ "bedrock_identifier": "wand", "model": "my_pack:wand" });
        let file = json!({ "format_version": 2, "items": { "minecraft:stick": [wand] } });
        let session = session_with(&[file]).await;
        let content = |components| {
            let stack = stack(&session, "minecraft:stick", components);
            Some(ItemStackTemplate {
                item_id: stack.java_id(),
                count: 3,
                data_components: stack.component_patch().cloned().unwrap_or_default(),
            })
        };
        let contents = vec![content(model("my_pack:wand")), None, content(DataComponents::new())];
        let mut components = DataComponents::new();
        components.put(DataComponentType::Container, DataComponentValue::Container(contents));

        let shulker_box = stack(&session, "minecraft:shulker_box", components);
        let tag = ItemTranslator::item_tag(&session, &shulker_box);
        let items: Vec<_> = tag.compound("tag").unwrap().compounds("Items").collect();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].string("Name"), "geyser_custom:wand");
        assert_eq!((items[0].int("Slot"), items[0].int("Count")), (0, 3));
        assert_eq!((items[1].string("Name"), items[1].int("Slot")), ("minecraft:stick", 2));
        // The client knows the name of what the server didn't change
        assert!(items[1].compound("tag").is_none());
    }
}
