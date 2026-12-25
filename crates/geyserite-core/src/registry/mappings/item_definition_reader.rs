//! The definitions of custom items in a mappings file
//!
//! Ported from: org/geysermc/geyser/registry/mappings/definition/GroupDefinitionReader.java
//! Ported from: org/geysermc/geyser/registry/mappings/definition/ItemDefinitionReader.java
//! Ported from: org/geysermc/geyser/registry/mappings/definition/ItemDefinitionReaders.java
//! Ported from: org/geysermc/geyser/registry/mappings/definition/LegacyDefinitionReader.java
//! Ported from: org/geysermc/geyser/registry/mappings/definition/SingleDefinitionReader.java

use std::sync::Arc;

use geyserite_api::{
    CustomItemBedrockOptionsBuilder, CustomItemDefinition, CustomItemDefinitionBuilder,
    CustomItemIcons, Identifier, PredicateStrategy, RangeDispatchProperty,
};
use serde_json::Value;

use super::data_component_reader::read_data_component;
use super::item_predicate_reader::read_predicate;
use super::util::node_reader::{
    boolean, creative_category, geyser_identifier, hex_int, identifier, int, non_empty_string,
    non_negative_int, one_of, MappingResult, Node,
};
use crate::item::custom_v2::{
    GeyserCustomItemBedrockOptionsBuilder, GeyserCustomItemDefinitionBuilder,
};
use crate::item::GeyserRangeDispatchPredicate;
use crate::text::GeyserLocale;
use crate::translator::text::convert_message_raw;

#[derive(Clone, Copy)]
enum DefinitionType {
    Single,
    Group,
    Legacy,
}

const DEFINITION_TYPES: &[(&str, DefinitionType)] = &[
    ("definition", DefinitionType::Single),
    ("group", DefinitionType::Group),
    ("legacy", DefinitionType::Legacy),
];

const PREDICATE_STRATEGIES: &[(&str, PredicateStrategy)] =
    &[("and", PredicateStrategy::And), ("or", PredicateStrategy::Or)];

/// Reads a definition, or all those of a group. The ones before an error in a group are kept.
pub fn read_definition(
    node: &Node,
    vanilla_item: &Identifier,
    parent_model: Option<&Identifier>,
    consumer: &mut dyn FnMut(Arc<dyn CustomItemDefinition>),
) -> MappingResult<()> {
    let kind = node.optional("type", one_of("ItemDefinitionReaders", DEFINITION_TYPES))?;
    let model = |context| {
        let model = Node::new(node.value, context).optional("model", identifier)?;
        Ok(model.or_else(|| parent_model.cloned()))
    };
    match kind.unwrap_or(DefinitionType::Single) {
        DefinitionType::Group => {
            const CONTEXT: &str = "group item definition";
            let model = model(CONTEXT.to_string())?;
            let Some(Value::Array(definitions)) = node.value.get("definitions") else {
                return Err(Node::new(node.value, CONTEXT).error(
                    "reading item definitions in group",
                    "group has no definitions key, or it wasn't an array",
                ));
            };
            for definition in definitions {
                let node = Node::new(definition, CONTEXT);
                read_definition(&node, vanilla_item, model.as_ref(), consumer)?;
            }
        }
        DefinitionType::Single => {
            let (identifier, context) = read_bedrock_identifier(node.value, "single")?;
            let node = Node::new(node.value, context.clone());
            let model =
                model(context)?.ok_or_else(|| node.error("reading item model", "no model present"))?;
            let builder = GeyserCustomItemDefinitionBuilder::new(identifier, model);
            consumer(read_base(builder, &node)?);
        }
        DefinitionType::Legacy => {
            let (identifier, context) = read_bedrock_identifier(node.value, "legacy")?;
            let node = Node::new(node.value, context);
            let data = f64::from(node.required("custom_model_data", int)?);
            let mut builder = GeyserCustomItemDefinitionBuilder::new(identifier, vanilla_item.clone());
            let property = RangeDispatchProperty::CustomModelData;
            builder.predicate(Arc::new(GeyserRangeDispatchPredicate::new(property, data)));
            consumer(read_base(builder, &node)?);
        }
    }
    Ok(())
}

/// The identifier, and the context that makes its definition easy to find in the file
fn read_bedrock_identifier(value: &Value, kind: &str) -> MappingResult<(Identifier, String)> {
    let node = Node::new(value, format!("{kind} item definition"));
    let identifier = node.required("bedrock_identifier", geyser_identifier)?;
    let context = format!("item definition (bedrock identifier={identifier})");
    Ok((identifier, context))
}

fn read_base(
    mut builder: GeyserCustomItemDefinitionBuilder,
    node: &Node,
) -> MappingResult<Arc<dyn CustomItemDefinition>> {
    if let Some(priority) = node.optional("priority", int)? {
        builder.priority(priority);
    }
    let definition = node.object()?;
    if let Some(name) = definition.get("display_name") {
        if !is_component(name) {
            let error = format!("error while reading: {name} is not a text component");
            return Err(node.error("reading display name", &error));
        }
        let locale = GeyserLocale::get_default_locale();
        builder.display_name(convert_message_raw(&name.to_string(), &locale));
    }

    let strategy =
        node.optional("predicate_strategy", one_of("PredicateStrategy", PREDICATE_STRATEGIES))?;
    if let Some(strategy) = strategy {
        builder.predicate_strategy(strategy);
    }
    match definition.get("predicate") {
        None => {}
        Some(predicate @ Value::Object(_)) => {
            builder.predicate(read_predicate(predicate, node)?);
        }
        Some(Value::Array(predicates)) => {
            for predicate in predicates {
                builder.predicate(read_predicate(predicate, node)?);
            }
        }
        Some(_) => {
            let error = "expected predicate key to be a list of predicates or a predicate";
            return Err(node.error("reading predicates", error));
        }
    }

    if let Some(options) = definition.get("bedrock_options") {
        let options = read_bedrock_options(&node.inside(options, "bedrock options"), node)?;
        builder
            .bedrock_options(options)
            .map_err(|error| node.error("reading bedrock options", &error))?;
    }
    match definition.get("components") {
        None => {}
        Some(Value::Object(components)) => {
            for (key, value) in components {
                read_data_component(&mut builder, key, value, node)?;
            }
        }
        Some(_) => return Err(node.error("reading components", "components key must be an object")),
    }
    Box::new(builder).build().map_err(|error| node.error("building definition", &error.to_string()))
}

fn read_bedrock_options(
    node: &Node,
    definition: &Node,
) -> MappingResult<Box<dyn CustomItemBedrockOptionsBuilder>> {
    let mut options = Box::new(GeyserCustomItemBedrockOptionsBuilder::default());
    if let Some(allow_offhand) = node.optional("allow_offhand", boolean)? {
        options.allow_offhand(allow_offhand);
    }
    let object = node.object()?;
    match object.get("icons") {
        Some(_) if object.contains_key("icon") => {
            let error = "bedrock options must specify 'icon' or 'icons', not both";
            return Err(node.error("reading icon data", error));
        }
        Some(icons @ Value::Object(_)) => {
            let icons = definition.inside(icons, "icon data");
            options.icons(CustomItemIcons {
                default_icon: icons.optional("default", non_empty_string)?,
                dyed_icon: icons.optional("dyed", non_empty_string)?,
            });
        }
        Some(_) => return Err(definition.error("reading icon data", "icons key must be an object")),
        None => {
            options.icon(node.optional("icon", non_empty_string)?);
        }
    }
    if let Some(display_handheld) = node.optional("display_handheld", boolean)? {
        options.display_handheld(display_handheld);
    }
    if let Some(protection) = node.optional("protection_value", non_negative_int)? {
        let error = |error: String| node.error("reading key \"protection_value\"", &error);
        options.protection_value(protection).map_err(error)?;
    }
    if let Some(category) = node.optional("creative_category", creative_category)? {
        options.creative_category(category);
    }
    options.creative_group(node.optional("creative_group", non_empty_string)?);
    let tags = node.optional_array("tags", identifier)?;
    options.tags(tags.map(|tags| tags.into_iter().collect()));
    if let Some(dyeable) = object.get("dyeable") {
        let color = node.with(dyeable).required("default_color", hex_int)?;
        let error = |error: String| node.error("reading key \"default_color\"", &error);
        options.dyeable(color).map_err(error)?;
    }
    Ok(options)
}

/// Whether Java can read it as a text component
fn is_component(value: &Value) -> bool {
    const CONTENTS: [&str; 7] =
        ["text", "translate", "score", "selector", "keybind", "nbt", "sprite"];
    match value {
        Value::Null => false,
        Value::Array(components) => !components.is_empty() && components.iter().all(is_component),
        Value::Object(component) => CONTENTS.iter().any(|key| component.contains_key(*key)),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use geyserite_api::item::custom::v2::component::java;
    use geyserite_api::{
        ChargeType, ChargedProjectile, CreativeCategory, Holders, ItemPredicateContext,
        MinecraftPredicateContext,
    };
    use serde_json::json;

    use super::*;

    struct Context {
        dimension: Identifier,
        components: Vec<Identifier>,
        projectiles: Vec<ChargedProjectile>,
        damage: i32,
        fishing: bool,
    }

    impl Default for Context {
        fn default() -> Self {
            Self {
                dimension: id("overworld"),
                components: vec![id("food")],
                projectiles: vec![ChargedProjectile::new(ChargeType::Rocket, 1).unwrap()],
                damage: 5,
                fishing: false,
            }
        }
    }

    impl MinecraftPredicateContext for Context {
        fn dimension(&self) -> &Identifier {
            &self.dimension
        }
    }

    impl ItemPredicateContext for Context {
        fn count(&self) -> i32 {
            32
        }
        fn max_stack_size(&self) -> i32 {
            64
        }
        fn damage(&self) -> i32 {
            self.damage
        }
        fn max_damage(&self) -> i32 {
            10
        }
        fn has_fishing_rod_cast(&self) -> bool {
            self.fishing
        }
        fn unbreakable(&self) -> bool {
            false
        }
        fn bundle_fullness(&self) -> f32 {
            0.5
        }
        fn trim_material(&self) -> Option<&Identifier> {
            None
        }
        fn charged_projectiles(&self) -> &[ChargedProjectile] {
            &self.projectiles
        }
        fn components(&self) -> &[Identifier] {
            &self.components
        }
        fn custom_model_data_flag(&self, index: usize) -> bool {
            index == 1
        }
        fn custom_model_data_string(&self, index: usize) -> Option<&str> {
            (index == 0).then_some("7")
        }
        fn custom_model_data_float(&self, index: usize) -> f32 {
            [1.5, 100.0].get(index).copied().unwrap_or(0.0)
        }
    }

    fn id(text: &str) -> Identifier {
        Identifier::parse(text).unwrap()
    }

    fn read(value: Value) -> (Vec<Arc<dyn CustomItemDefinition>>, Option<String>) {
        let mut definitions = Vec::new();
        let node = Node::new(&value, "item definition(s) for vanilla Java item minecraft:stick");
        let result = read_definition(&node, &id("stick"), None, &mut |it| definitions.push(it));
        (definitions, result.err().map(|error| error.message))
    }

    fn read_one(value: Value) -> Arc<dyn CustomItemDefinition> {
        let (mut definitions, error) = read(value);
        assert_eq!(error, None);
        assert_eq!(definitions.len(), 1);
        definitions.remove(0)
    }

    fn matches(predicate: Value, context: &Context) -> bool {
        let definition = read_one(json!({
            "bedrock_identifier": "wand", "model": "wand", "predicate": predicate
        }));
        definition.predicates()[0].test(context)
    }

    #[test]
    fn every_option_is_read() {
        let definition = read_one(json!({
            "type": "definition",
            "bedrock_identifier": "ruby_sword",
            "model": "my_pack:ruby_sword",
            "display_name": { "text": "Ruby", "color": "red", "extra": [" Sword"] },
            "priority": 3,
            "predicate_strategy": "or",
            "bedrock_options": {
                "icon": "ruby",
                "allow_offhand": false,
                "display_handheld": true,
                "protection_value": 4,
                "creative_category": "item_command_only",
                "creative_group": "itemGroup.name.sword",
                "tags": ["my_pack:sharp", "red"]
            }
        }));
        assert_eq!(definition.bedrock_identifier().to_string(), "geyser_custom:ruby_sword");
        assert_eq!(definition.model().to_string(), "my_pack:ruby_sword");
        assert_eq!(definition.display_name(), "§cRuby Sword");
        assert_eq!(definition.priority(), 3);
        assert_eq!(definition.predicate_strategy(), PredicateStrategy::Or);
        assert!(definition.old_item().is_none());
        let options = definition.bedrock_options();
        assert_eq!(definition.icon(), "ruby");
        assert!(!options.allow_offhand() && options.display_handheld());
        assert_eq!(options.protection_value(), 4);
        assert_eq!(options.creative_category(), CreativeCategory::ItemCommandOnly);
        assert_eq!(options.creative_group(), Some("itemGroup.name.sword"));
        assert!(options.tags().contains(&id("minecraft:red")) && options.tags().len() == 2);
    }

    #[test]
    fn items_can_have_another_icon_when_dyed() {
        let options = |options: Value| {
            read(json!({ "bedrock_identifier": "hat", "model": "hat", "bedrock_options": options }))
        };
        let (definitions, _) = options(json!({
            "icons": { "default": "hat", "dyed": "hat_dyed" }, "dyeable": { "default_color": "#A06540" }
        }));
        assert_eq!(definitions[0].icon(), "hat");
        let read = definitions[0].bedrock_options();
        assert_eq!(read.icons().dyed_icon.as_deref(), Some("hat_dyed"));
        assert_eq!(read.default_dyeable_color(), Some(0xA06540));

        for (wrong, expected) in [
            (json!({ "icon": "a", "icons": {} }), "must specify 'icon' or 'icons', not both"),
            (json!({ "icons": "a" }), "icons key must be an object"),
            (json!({ "icons": { "dyed": "a" } }), "not marked as dyeable"),
            (json!({ "dyeable": {} }), "key is required but was not present"),
            (json!({ "dyeable": { "default_color": "red" } }), "failed to parse hexadecimal string: red"),
            (json!({ "dyeable": { "default_color": "1000000" } }), "between 0x000000 and 0xFFFFFF"),
        ] {
            let (definitions, error) = options(wrong);
            assert!(definitions.is_empty());
            let error = error.unwrap();
            assert!(error.contains(expected), "{error}");
        }
    }

    #[test]
    fn the_defaults_are_those_of_java() {
        let definition =
            read_one(json!({ "bedrock_identifier": "a:b/c", "model": "stick", "display_name": 5 }));
        assert_eq!(definition.icon(), "a.b_c");
        assert_eq!(definition.display_name(), "5");
        assert!(definition.bedrock_options().allow_offhand());
        assert_eq!(definition.bedrock_options().creative_category(), CreativeCategory::None);
        assert_eq!(definition.predicate_strategy(), PredicateStrategy::And);

        let definition = read_one(json!({ "bedrock_identifier": "wand", "model": "stick" }));
        assert_eq!(definition.display_name(), "geyser_custom:wand");
    }

    #[test]
    fn groups_pass_on_their_model_and_keep_what_was_read() {
        let (definitions, error) = read(json!({
            "type": "group",
            "model": "my_pack:base",
            "definitions": [
                { "bedrock_identifier": "a" },
                { "type": "GROUP", "definitions": [{ "bedrock_identifier": "b", "model": "own" }] },
                { "bedrock_identifier": "minecraft:c" },
                { "bedrock_identifier": "d" }
            ]
        }));
        let models: Vec<_> = definitions.iter().map(|it| it.model().to_string()).collect();
        assert_eq!(models, ["my_pack:base", "minecraft:own"]);
        assert_eq!(
            error.unwrap(),
            "While reading key \"bedrock_identifier\" in single item definition: namespace cannot \
             be minecraft (node was \"minecraft:c\")"
        );
        let (_, error) = read(json!({ "type": "group" }));
        assert!(error.unwrap().ends_with("group has no definitions key, or it wasn't an array"));
    }

    #[test]
    fn legacy_definitions_use_the_vanilla_model() {
        let definition = read_one(json!({
            "type": "legacy", "bedrock_identifier": "wand", "custom_model_data": 2
        }));
        assert_eq!(definition.model(), &id("stick"));
        let expected = GeyserRangeDispatchPredicate::new(RangeDispatchProperty::CustomModelData, 2.0);
        assert!(definition.predicates()[0].is_equal(&expected));
    }

    #[test]
    fn conditions_can_be_negated() {
        let condition = |property: &str, expected: bool, context: &Context| {
            matches(
                json!({ "type": "condition", "property": property, "expected": expected }),
                context,
            )
        };
        let mut context = Context::default();
        assert!(condition("damaged", true, &context) && !condition("damaged", false, &context));
        assert!(!condition("broken", true, &context));
        context.damage = 9;
        assert!(condition("broken", true, &context));
        assert!(condition("fishing_rod_cast", false, &context));
        assert!(matches(
            json!({ "type": "condition", "property": "custom_model_data", "index": 1 }),
            &context
        ));
        let has = |component: &str| {
            let predicate =
                json!({ "type": "condition", "property": "has_component", "component": component });
            matches(predicate, &context)
        };
        assert!(has("food") && has("minecraft:food") && !has("minecraft:tool"));
    }

    #[test]
    fn values_have_to_be_the_same() {
        let context = Context::default();
        let is = |property: &str, value: Value| {
            matches(json!({ "type": "match", "property": property, "value": value }), &context)
        };
        assert!(is("charge_type", json!("rocket")) && !is("charge_type", json!("arrow")));
        assert!(is("context_dimension", json!("overworld")));
        assert!(!is("context_dimension", json!("my_pack:void")));
        assert!(!is("trim_material", json!("quartz")));
        // Numbers are texts too
        assert!(is("custom_model_data", json!(7)) && !is("custom_model_data", json!("8")));
    }

    #[test]
    fn thresholds_are_scaled_and_have_the_type_of_the_value() {
        let context = Context::default();
        let above = |mut predicate: Value| {
            predicate["type"] = json!("range_dispatch");
            matches(predicate, &context)
        };
        assert!(above(json!({ "property": "custom_model_data", "threshold": 3, "scale": 2 })));
        assert!(!above(json!({ "property": "custom_model_data", "threshold": 1.6 })));
        assert!(above(json!({ "property": "custom_model_data", "threshold": 100, "index": 1 })));
        assert!(above(json!({ "property": "damage", "threshold": 5.9 })));
        assert!(!above(json!({ "property": "damage", "threshold": 6 })));
        assert!(above(json!({ "property": "damage", "threshold": 0.5, "normalize": true })));
        assert!(!above(json!({ "property": "count", "threshold": 0.6, "normalize": true })));
        assert!(above(json!({ "property": "bundle_fullness", "threshold": 0.5 })));
        // Nothing is as much as infinity
        assert!(!above(json!({ "property": "custom_model_data", "threshold": 1, "scale": 0 })));
    }

    #[test]
    fn components_need_no_namespace() {
        let definition = read_one(json!({
            "bedrock_identifier": "wand", "model": "wand",
            "components": {
                "max_stack_size": 16,
                "minecraft:max_damage": "250",
                "consumable": { "animation": "drink" },
                "equippable": { "slot": "chest" },
                "food": { "nutrition": 2, "saturation": 1.5, "can_always_eat": true },
                "use_cooldown": { "seconds": 1.5, "cooldown_group": "wands" },
                "enchantable": { "value": 10 },
                "tool": {},
                "enchantment_glint_override": true,
                "attack_range": { "max_reach": 4 },
                "kinetic_weapon": {
                    "delay_ticks": 3, "dismount_conditions": { "max_duration_ticks": 20 }
                },
                "piercing_weapon": {},
                "attack_animation": {},
                "use_effects": { "speed_multiplier": 1 },
                "!repairable": {}
            }
        }));
        let components = definition.components();
        assert_eq!(components.key_set().count(), 14);
        assert_eq!(components.get(&java::max_stack_size()), Some(&16));
        assert_eq!(components.get(&java::max_damage()), Some(&250));
        assert_eq!(components.get(&java::enchantable()), Some(&10));
        let consumable = components.get(&java::consumable()).unwrap();
        assert_eq!(consumable.consume_seconds, 1.6);
        assert_eq!(consumable.animation, java::ConsumeAnimation::Drink);
        let cooldown = components.get(&java::use_cooldown()).unwrap();
        assert_eq!(cooldown.cooldown_group, Some(id("wands")));
        assert_eq!(components.get(&java::attack_range()).unwrap().max_reach, 4.0);
        assert_eq!(components.get(&java::attack_animation()).unwrap().duration, 6);
        assert!(components.get(&java::tool()).unwrap().can_destroy_blocks_in_creative);
        assert_eq!(definition.removed_components(), [id("repairable")]);
    }

    #[test]
    fn repairable_is_an_item_a_list_or_a_tag() {
        let items = |items: Value| {
            let definition = read_one(json!({
                "bedrock_identifier": "wand", "model": "wand",
                "components": { "repairable": { "items": items } }
            }));
            definition.components().get(&java::repairable()).unwrap().items.clone()
        };
        assert_eq!(items(json!("stick")), Holders::of(id("stick")));
        let two = [id("stick"), id("stone")];
        assert_eq!(items(json!(["stick", "stone"])), Holders::of_many(two).unwrap());
        assert_eq!(items(json!("#planks")), Holders::of_tag(id("planks")));
    }

    #[test]
    fn errors_name_the_definition() {
        let error = |key: &str, value: Value| {
            let mut definition = json!({ "bedrock_identifier": "wand", "model": "wand" });
            definition[key] = value;
            let (definitions, error) = read(definition);
            assert!(definitions.is_empty());
            error.unwrap()
        };
        const ITEM: &str = "item definition (bedrock identifier=geyser_custom:wand)";
        assert_eq!(
            error("components", json!({ "attack_range": { "max_reach": 65 } })),
            format!(
                "While reading key \"max_reach\" in component attack_range in {ITEM}: number must \
                 be in range [0.0, 64.0] (node was 65)"
            )
        );
        assert_eq!(
            error("components", json!({ "lore": [] })),
            format!("While reading data components in {ITEM}: unknown data component lore")
        );
        assert_eq!(
            error("components", json!({ "food": {}, "!food": {} })),
            format!(
                "While reading data components in component food in {ITEM}: \
                 Tried to add earlier removed component minecraft:food"
            )
        );
        assert_eq!(
            error("predicate", json!([{ "type": "condition", "property": "burnt" }])),
            format!(
                "While reading key \"property\" in condition predicate in {ITEM}: unknown element \
                 in enum ItemConditionProperty, must be one of [broken, damaged, \
                 custom_model_data, has_component, fishing_rod_cast] (node was \"burnt\")"
            )
        );
        assert_eq!(
            error("predicate", json!({ "type": "maybe" })),
            format!(
                "While reading predicate in maybe predicate in {ITEM}: unknown predicate type maybe"
            )
        );
        assert!(error("predicate", json!("condition")).starts_with("While reading predicates in"));
        assert!(error("display_name", json!({})).starts_with("While reading display name in"));
        assert!(error("bedrock_options", json!({ "icon": "" })).contains("in bedrock options in"));
        let (_, error) = read(json!({ "bedrock_identifier": "wand" }));
        assert_eq!(
            error.unwrap(),
            format!("While reading item model in {ITEM}: no model present")
        );
        let (_, error) = read(json!({ "name": "wand", "model": "wand" }));
        assert_eq!(
            error.unwrap(),
            "While reading key \"bedrock_identifier\" in single item definition: \
             key is required but was not present"
        );
    }
}
