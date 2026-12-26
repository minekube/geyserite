//! The names of items, and lines of their lore
//!
//! Java decides the name of an item with its components, its kind and its rarity. Bedrock puts its
//! own format codes in front of names and lore, so only the ones that differ from them are sent.
//!
//! Ported from: org/geysermc/geyser/translator/item/ItemTranslator.java
//! Ported from: org/geysermc/geyser/item/type/PlayerHeadItem.java

use geyserite_protocol_java::data::{DataComponentType, DataComponents};
use serde_json::{json, Map, Value};

use super::item_translator::is_potion;
use super::potion_text::potion_name;
use crate::item::{tooltip_options, Rarity};
use crate::registry::ItemMapping;
use crate::translator::component::to_bedrock_after;
use crate::translator::component_node::Node;
use crate::translator::text::{is_java_blank, parse_component, BedrockStyle};

const PLAIN: BedrockStyle = BedrockStyle { color: None, obfuscated: false, bold: false, italic: false };
/// What the client puts in front of a name. The color is the one of its own rarity, which isn't
/// known here.
const BEDROCK_NAME_STYLE: BedrockStyle = BedrockStyle { italic: true, ..PLAIN };
/// What the client puts in front of every line of the lore
const BEDROCK_LORE_STYLE: BedrockStyle = BedrockStyle { color: Some('5'), italic: true, ..PLAIN };
/// What the client puts in front of every line about the contents of a shulker box
const BEDROCK_CONTENT_LINE_STYLE: BedrockStyle = BedrockStyle { color: Some('7'), ..PLAIN };
/// How Java shows these lines. The client appends the count to the name.
const JAVA_CONTENT_LINE_STYLE: BedrockStyle = BedrockStyle { color: Some('f'), ..PLAIN };

/// Appends a component to the ones that belong to another one
pub(super) fn append(parent: &mut Map<String, Value>, child: Value) {
    match parent.entry("extra").or_insert_with(|| json!([])) {
        Value::Array(extra) => extra.push(child),
        single => *single = json!([single.take(), child]),
    }
}

/// The component as an object, which has these styles unless it has others itself
pub(super) fn with_fallback_style(component: Value, style: &[(&str, Value)]) -> Map<String, Value> {
    let mut component = match component {
        Value::Object(component) => component,
        // The first one is the parent of the others
        Value::Array(components) if !components.is_empty() => {
            let mut components = components.into_iter();
            let mut parent = with_fallback_style(components.next().unwrap_or_default(), &[]);
            components.for_each(|child| append(&mut parent, child));
            parent
        }
        text => Map::from_iter([("text".to_string(), text)]),
    };
    for (key, value) in style {
        component.entry(*key).or_insert_with(|| value.clone());
    }
    component
}

/// The name of an item as it is in Java's tooltip, `None` if the client's own is right.
///
/// `patch` is what the server sent, and `components` all that the item has.
///
/// Ported from: `ItemTranslator.getCustomName`
pub fn custom_name(
    patch: Option<&DataComponents>,
    components: &DataComponents,
    mapping: &ItemMapping,
    locale: &str,
) -> Option<String> {
    if patch.is_some_and(tooltip_options::hide_tooltip) {
        // Java doesn't show a tooltip then, so there is no name either
        return Some(String::new());
    }
    let name = hover_name(patch, components, mapping)?;
    let mut style = vec![("color", rarity(patch, components).color().into())];
    if patch.is_some_and(|patch| patch.contains(DataComponentType::CustomName)) {
        // The title of a book isn't italic
        style.push(("italic", true.into()));
    }
    let name = with_fallback_style(name, &style);
    Some(to_bedrock_after(&Node::from(&name.into()), locale, BEDROCK_NAME_STYLE, None))
}

/// The name of an item in the contents of a shulker box, which has no rarity.
///
/// Ported from: `ItemTranslator.getContainerLineName`
pub fn container_line_name(
    patch: &DataComponents,
    components: &DataComponents,
    mapping: &ItemMapping,
    locale: &str,
) -> Option<String> {
    let name = hover_name(Some(patch), components, mapping)?;
    let name = with_fallback_style(name, &[("color", "white".into())]);
    Some(to_bedrock_after(&Node::from(&name.into()), locale, BEDROCK_CONTENT_LINE_STYLE, Some(JAVA_CONTENT_LINE_STYLE)))
}

/// The name a player gave to the item, or the title of a written book. Only these are shown on
/// item frames and stay in an anvil.
///
/// Ported from: `ItemTranslator.getJavaCustomName`
pub fn java_custom_name(patch: Option<&DataComponents>) -> Option<Value> {
    let patch = patch?;
    if let Some(name) = patch.get_text_component(DataComponentType::CustomName) {
        return Some(parse_component(name));
    }
    let title = &patch.get_written_book()?.title.raw;
    (!is_java_blank(title)).then(|| title.as_str().into())
}

/// The name of an item without its rarity, `None` if the client's own is right.
///
/// Ported from: `ItemTranslator.getHoverName`
pub fn hover_name(
    patch: Option<&DataComponents>,
    components: &DataComponents,
    mapping: &ItemMapping,
) -> Option<Value> {
    java_custom_name(patch)
        .or_else(|| java_name(patch?, components, &mapping.java_identifier))
        .or_else(|| java_only_name(mapping))
}

/// The name that the item has without one of a player
///
/// Ported from: `Item.javaName` and `PlayerHeadItem.javaName`
pub fn java_name(patch: &DataComponents, components: &DataComponents, java_identifier: &str) -> Option<Value> {
    if is_potion(java_identifier) || java_identifier == "minecraft:tipped_arrow" {
        return potion_name(patch, components, java_identifier);
    }
    if java_identifier == "minecraft:player_head" {
        // Only the name in the component counts, never one that is looked up
        if let Some(name) = patch.get_profile().and_then(|profile| profile.name.as_deref()) {
            return Some(json!({"translate": "block.minecraft.player_head.named", "with": [{"text": name}]}));
        }
    }
    item_name(patch)
}

pub(super) fn item_name(patch: &DataComponents) -> Option<Value> {
    patch.get_text_component(DataComponentType::ItemName).map(parse_component)
}

/// The name of an item that Bedrock shows as another one
fn java_only_name(mapping: &ItemMapping) -> Option<Value> {
    mapping.translation_string.as_ref().map(|key| json!({"translate": key}))
}

/// Ported from: `ItemTranslator.javaRarity`
fn rarity(patch: Option<&DataComponents>, components: &DataComponents) -> Rarity {
    let rarity = components.get_int(DataComponentType::Rarity).map_or(Rarity::Common, Rarity::from_id);
    let enchantments = patch.and_then(DataComponents::get_enchantments);
    if enchantments.is_some_and(|it| !it.enchantments.is_empty()) {
        rarity.raised()
    } else {
        rarity
    }
}

/// A line of lore that already has the style of Java
///
/// Ported from: `ItemTranslator.convertLoreLine`
pub(super) fn lore_line(line: Value, locale: &str) -> String {
    let line = to_bedrock_after(&Node::from(&line), locale, BEDROCK_LORE_STYLE, None);
    if line.starts_with('{') {
        // The client would read this as rawtext. The color it has anyway prevents that.
        return format!("§5{line}");
    }
    line
}

/// Ported from: `ItemNameStyleTest`
#[cfg(test)]
mod tests {
    use geyserite_protocol_java::data::component::{Filterable, WrittenBookContent};
    use geyserite_protocol_java::data::{
        DataComponentValue, Enchantment, ItemEnchantments, PotionContents, ResolvableProfile, TooltipDisplay,
    };

    use super::*;
    use crate::inventory::Potion;
    use crate::text::MinecraftLocale;

    /// Only these tests use this language
    const LOCALE: &str = "zz_item_names";

    fn mapping(java_identifier: &str) -> ItemMapping {
        ItemMapping {
            java_id: 1,
            bedrock_runtime_id: 1,
            bedrock_identifier: java_identifier.to_string(),
            vanilla_bedrock_identifier: java_identifier.to_string(),
            java_identifier: java_identifier.to_string(),
            translation_string: None,
            is_block: false,
            is_entity_placer: false,
            bedrock_block_runtime_id: None,
            default_block_state_id: 0,
            bedrock_data: 0,
        }
    }

    /// The names for these components in the tooltip and in a shulker box
    fn names(patch: &DataComponents, base: &DataComponents, mapping: &ItemMapping) -> [Option<String>; 2] {
        let translations = json!({
            "item.minecraft.test_item": "Test Item",
            "item.minecraft.potion.effect.empty": "Uncraftable Potion",
            "item.minecraft.potion.effect.leaping": "Potion of Leaping",
            "item.minecraft.potion.effect.brew": "Special brew",
            "block.minecraft.player_head": "Player Head",
            "block.minecraft.player_head.named": "%s's Head",
            "test.with_args": "%s and %s",
        });
        MinecraftLocale::load_locale_from_string(LOCALE, &translations.to_string()).unwrap();
        let mut components = base.clone();
        patch.apply_patch_to(&mut components);
        [
            custom_name(Some(patch), &components, mapping, LOCALE),
            container_line_name(patch, &components, mapping, LOCALE),
        ]
    }

    fn name(patch: &DataComponents) -> Option<String> {
        let [name, _] = names(patch, &DataComponents::new(), &mapping("minecraft:test_item"));
        name
    }

    fn shulker_line(patch: &DataComponents) -> Option<String> {
        let [_, line] = names(patch, &DataComponents::new(), &mapping("minecraft:test_item"));
        line
    }

    #[track_caller]
    fn assert_name(expected: &str, patch: &DataComponents) {
        assert_eq!(name(patch).as_deref(), Some(expected));
    }

    #[track_caller]
    fn assert_shulker_line(expected: &str, patch: &DataComponents) {
        assert_eq!(shulker_line(patch).as_deref(), Some(expected));
    }

    fn with(component: DataComponentType, value: DataComponentValue) -> DataComponents {
        let mut components = DataComponents::new();
        components.put(component, value);
        components
    }

    fn named(component: DataComponentType, name: Value, rarity: Option<Rarity>) -> DataComponents {
        let mut components = with(component, DataComponentValue::TextComponent(name.to_string()));
        if let Some(rarity) = rarity {
            components.put(DataComponentType::Rarity, DataComponentValue::Int(rarity as i32));
        }
        components
    }

    fn custom(name: Value, rarity: Option<Rarity>) -> DataComponents {
        named(DataComponentType::CustomName, name, rarity)
    }

    fn item(name: Value, rarity: Option<Rarity>) -> DataComponents {
        named(DataComponentType::ItemName, name, rarity)
    }

    fn enchanted(mut components: DataComponents) -> DataComponents {
        components.set_enchantments(ItemEnchantments { enchantments: vec![Enchantment { id: 0, level: 1 }] });
        components
    }

    fn book(title: &str) -> DataComponents {
        let content = WrittenBookContent {
            title: Filterable::new(title.to_string()),
            author: String::new(),
            generation: 0,
            pages: vec![],
            resolved: true,
        };
        with(DataComponentType::WrittenBookContent, DataComponentValue::WrittenBookContent(Box::new(content)))
    }

    // Custom names: the client already applies the italic style, the color is always sent

    #[test]
    fn custom_names_only_need_a_color() {
        assert_name("§fcustom", &custom(json!("custom"), None));
        assert_name("§dcustom", &custom(json!("custom"), Some(Rarity::Epic)));
        assert_name("§ccustom", &custom(json!({"text": "custom", "color": "red"}), Some(Rarity::Rare)));
    }

    #[test]
    fn custom_names_that_are_not_italic_need_a_reset() {
        assert_name("§r§fcustom", &custom(json!({"text": "custom", "italic": false}), None));
        let apple = json!({"text": "Rare Apple", "italic": false});
        assert_name("§r§bRare Apple", &custom(apple, Some(Rarity::Rare)));
    }

    #[test]
    fn parts_of_a_name_only_change_what_differs() {
        let name = json!({"text": "custom", "extra": [
            {"text": "Name", "color": "green"}, {"text": "Text", "color": "yellow"}, {"text": "Test"},
        ]});
        assert_name("§fcustom§aName§eText§fTest", &custom(name, None));
        let bold = json!({"text": "a", "extra": [{"text": "b", "bold": true}, {"text": "c"}]});
        assert_name("§fa§lb§r§f§oc", &custom(bold, None));
        // The first component of a list is the parent of the others
        assert_name("§ca§lb", &custom(json!([{"text": "a", "color": "red"}, {"text": "b", "bold": true}]), None));
    }

    #[test]
    fn custom_names_come_before_item_names() {
        let mut components = custom(json!("custom"), Some(Rarity::Rare));
        components.put(DataComponentType::ItemName, DataComponentValue::TextComponent("\"itemName\"".into()));
        assert_name("§bcustom", &components);
    }

    #[test]
    fn an_item_without_its_rarity_is_common() {
        let epic = with(DataComponentType::Rarity, DataComponentValue::Int(Rarity::Epic as i32));
        let mut patch = custom(json!("custom"), None);
        let mapping = mapping("minecraft:dragon_egg");
        assert_eq!(names(&patch, &epic, &mapping)[0].as_deref(), Some("§dcustom"));
        patch.mark_removed(DataComponentType::Rarity);
        assert_eq!(names(&patch, &epic, &mapping)[0].as_deref(), Some("§fcustom"));
    }

    // Item names are never italic

    #[test]
    fn item_names_are_not_italic() {
        assert_name("§r§fitemName", &item(json!("itemName"), None));
        assert_name("§r§ditemName", &item(json!("itemName"), Some(Rarity::Epic)));
        let green = json!({"text": "itemName", "color": "green"});
        assert_name("§r§aitemName", &item(green, Some(Rarity::Epic)));
    }

    #[test]
    fn enchantments_raise_the_rarity() {
        let custom = |rarity| custom(json!("custom"), rarity);
        assert_name("§bcustom", &enchanted(custom(None)));
        assert_name("§bcustom", &enchanted(custom(Some(Rarity::Uncommon))));
        assert_name("§dcustom", &enchanted(custom(Some(Rarity::Rare))));
        assert_name("§dcustom", &enchanted(custom(Some(Rarity::Epic))));

        let mut without_any = custom(None);
        without_any.set_enchantments(ItemEnchantments { enchantments: vec![] });
        assert_name("§fcustom", &without_any);
        // On Bedrock the glint raises it, so the white has to be sent
        let mut glint = custom(None);
        glint.put(DataComponentType::EnchantmentGlintOverride, DataComponentValue::Bool(true));
        assert_name("§fcustom", &glint);
    }

    // Shulker boxes: the client shows a gray name with the count behind it

    #[test]
    fn names_in_shulker_boxes_are_white() {
        assert_shulker_line("§fcustom", &custom(json!("custom"), Some(Rarity::Epic)));
        assert_shulker_line("§fitemName", &item(json!("itemName"), Some(Rarity::Epic)));
        assert_shulker_line("§fTitle", &book("Title"));
    }

    #[test]
    fn the_count_in_a_shulker_box_is_always_white() {
        let red = json!({"text": "a", "extra": [{"text": "b", "color": "red"}]});
        assert_shulker_line("§fa§cb§f", &custom(red, None));
        let bold = json!({"text": "a", "extra": [{"text": "b", "bold": true}]});
        assert_shulker_line("§fa§lb§r§f", &custom(bold, None));
        assert_shulker_line("§f§ocustom§r§f", &custom(json!({"text": "custom", "italic": true}), None));
        assert_shulker_line("§f§cFoo§f", &item(json!("§cFoo"), None));
    }

    // The title of a written book is a custom name as well, but not italic

    #[test]
    fn books_are_named_by_their_title() {
        assert_name("§r§fTitle", &book("Title"));
        assert_eq!(name(&book(" ")), None);
        assert_eq!(name(&book("\u{a0}")), None);
        let mut components = book("Title");
        components.set_custom_name("\"custom\"".to_string());
        assert_name("§fcustom", &components);
    }

    // Potions are named by their contents and never by their item name

    #[test]
    fn potions_are_named_by_their_contents() {
        let empty = |components: &mut DataComponents| components.set_potion_contents(PotionContents::new(-1));
        let mut base = DataComponents::new();
        empty(&mut base);
        let name = |patch: &DataComponents| {
            let [name, _] = names(patch, &base, &mapping("minecraft:potion"));
            name
        };
        let mut components = item(json!("Foo"), None);
        components.set_potion_contents(Potion::Swiftness.to_component());
        assert_eq!(name(&components), None, "the client knows the name of the potion");
        // Without contents of its own it has the empty ones of the item
        assert_eq!(name(&item(json!("Mana"), None)).as_deref(), Some("§r§fUncraftable Potion"));

        let mut components = item(json!("X"), None);
        components.mark_removed(DataComponentType::PotionContents);
        assert_eq!(name(&components).as_deref(), Some("§r§fX"));

        let mut brew = PotionContents::new(-1);
        brew.custom_name = Some("brew".to_string());
        let mut components = DataComponents::new();
        components.set_potion_contents(brew);
        assert_eq!(name(&components).as_deref(), Some("§r§fSpecial brew"));
    }

    #[test]
    fn items_without_a_tooltip_have_an_empty_name() {
        let mut components = custom(json!("custom"), Some(Rarity::Epic));
        let display = TooltipDisplay { split_lines: false, hide_tooltip: true, hidden_components: vec![] };
        components.put(DataComponentType::TooltipDisplay, DataComponentValue::TooltipDisplay(Box::new(display)));
        assert_name("", &components);
        // The box doesn't care about the tooltip of what is inside
        assert_shulker_line("§fcustom", &components);
    }

    // Names from translations

    #[test]
    fn items_that_bedrock_does_not_have_use_the_translation() {
        let translation_string = Some("item.minecraft.test_item".to_string());
        let java_only = ItemMapping { translation_string, ..mapping("minecraft:test_item") };
        let rarity = |rarity: Rarity| with(DataComponentType::Rarity, DataComponentValue::Int(rarity as i32));
        let name = |patch| names(&patch, &DataComponents::new(), &java_only)[0].clone();
        assert_eq!(name(DataComponents::new()).as_deref(), Some("§r§fTest Item"));
        assert_eq!(name(rarity(Rarity::Epic)).as_deref(), Some("§r§dTest Item"));
        assert_eq!(name(enchanted(DataComponents::new())).as_deref(), Some("§r§bTest Item"));
        // Without anything from the server
        let name = custom_name(None, &rarity(Rarity::Rare), &java_only, LOCALE);
        assert_eq!(name.as_deref(), Some("§r§bTest Item"));
        assert_eq!(custom_name(None, &DataComponents::new(), &mapping("minecraft:test_item"), LOCALE), None);
    }

    #[test]
    fn arguments_of_a_translation_keep_their_color() {
        let name = json!({"translate": "test.with_args", "with": [
            {"text": "A", "color": "aqua"}, {"text": "B", "color": "red"},
        ]});
        assert_name("§bA§f and §cB", &custom(name, None));
        // A key without a translation is the text
        let name = json!({"translate": "custom%s%sTest", "with": [
            {"text": "Name", "color": "green"}, {"text": "Text", "color": "yellow"},
        ]});
        assert_name("§fcustom§aName§eText§fTest", &custom(name, None));
    }

    // Heads are named by their component

    #[test]
    fn heads_are_named_by_the_profile_in_their_component() {
        let head = |name: Option<&str>| {
            let mut components =
                with(DataComponentType::Rarity, DataComponentValue::Int(Rarity::Uncommon as i32));
            components.set_profile(ResolvableProfile {
                name: name.map(str::to_string),
                uuid: Some(uuid::Uuid::from_u128(1)),
                ..Default::default()
            });
            components
        };
        let assert_head = |expected: &str, components: &DataComponents| {
            let [name, _] = names(components, &DataComponents::new(), &mapping("minecraft:player_head"));
            assert_eq!(name.as_deref(), Some(expected));
        };
        let item_name = |text: Value| DataComponentValue::TextComponent(text.to_string());

        assert_head("§r§eSteve's Head", &head(Some("Steve")));
        // Even if the name could be looked up
        let mut components = head(None);
        let default_name = json!({"translate": "block.minecraft.player_head"});
        components.put(DataComponentType::ItemName, item_name(default_name));
        assert_head("§r§ePlayer Head", &components);

        let mut components = head(Some("Steve"));
        components.put(DataComponentType::ItemName, item_name(json!("itemName")));
        assert_head("§r§eSteve's Head", &components);
        components.set_custom_name("\"custom\"".to_string());
        assert_head("§ecustom", &components);
    }

    // Other lines of the tooltip that are lore on Bedrock

    #[test]
    fn lines_of_the_tooltip_are_gray() {
        let line = |line| lore_line(with_fallback_style(line, &[("color", "gray".into())]).into(), LOCALE);
        assert_eq!(line(json!("line")), "§r§7line");
        assert_eq!(line(json!({"text": "line", "color": "red"})), "§r§cline");
    }
}
