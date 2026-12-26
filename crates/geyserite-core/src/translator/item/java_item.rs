//! Turns items of Bedrock, which players take out of the creative menu, into those of Java
//!
//! Ported from: org/geysermc/geyser/translator/item/ItemTranslator.java
//! Ported from: org/geysermc/geyser/item/type/ArrowItem.java
//! Ported from: org/geysermc/geyser/item/type/BannerItem.java
//! Ported from: org/geysermc/geyser/item/type/EnchantedBookItem.java
//! Ported from: org/geysermc/geyser/item/type/FireworkRocketItem.java
//! Ported from: org/geysermc/geyser/item/type/FireworkStarItem.java
//! Ported from: org/geysermc/geyser/item/type/GoatHornItem.java
//! Ported from: org/geysermc/geyser/item/type/OminousBottleItem.java
//! Ported from: org/geysermc/geyser/item/type/PotionItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/item/ItemTranslator.java

use std::collections::HashMap;

use bedrock_protocol_rs::packet::ItemData;
use geyserite_protocol_java::data::component::{
    BannerPatternLayer, FireworkExplosion, Fireworks, Holder,
};
use geyserite_protocol_java::data::{
    DataComponentType, DataComponentValue, DataComponents, Enchantment, InstrumentHolder,
    ItemEnchantments, TooltipDisplay,
};
use nbtx::Value;

use super::item_translator::is_potion;
use crate::inventory::banner::OMINOUS_BANNER_PATTERN;
use crate::inventory::{GeyserInstrument, GeyserItemStack, Potion};
use crate::item::Rarity;
use crate::level::FireworkColor;
use crate::registry::java::{JavaRegistries, JavaRegistryProvider};
use crate::translator::item::ItemMappings;

type Compound = HashMap<String, Value>;

/// Ported from: `ItemTranslator.translateToJava` and the methods of the same name of each item
pub fn item_data_to_java(
    mappings: &ItemMappings,
    registries: &JavaRegistryProvider,
    data: &ItemData,
) -> GeyserItemStack {
    if data.is_air() {
        return GeyserItemStack::EMPTY;
    }
    let Some(mapping) = mappings.mapping_of(data) else {
        tracing::debug!("Missing mapping for bedrock item {data:?}");
        return GeyserItemStack::EMPTY;
    };
    let mut java_id = mapping.java_id;
    let mut components = DataComponents::new();
    let damage = data.damage;

    match mapping.java_identifier.as_str() {
        "minecraft:arrow" => {
            if let Some(potion) = Potion::from_tipped_arrow_damage(damage as i16) {
                if let Some(tipped) = mappings.get_by_identifier("minecraft:tipped_arrow") {
                    java_id = tipped.java_id;
                }
                components.set_potion_contents(potion.to_component());
            }
        }
        "minecraft:ominous_bottle" if damage != 0 => components
            .put(DataComponentType::OminousBottleAmplifier, DataComponentValue::Int(damage)),
        "minecraft:goat_horn" => components.put(
            DataComponentType::Instrument,
            // This could cause an issue since -1 is returned for non-vanilla goat horns
            DataComponentValue::Instrument(Box::new(InstrumentHolder::RegistryId(
                GeyserInstrument::bedrock_id_to_java(registries, damage),
            ))),
        ),
        identifier if is_potion(identifier) => {
            if let Some(potion) = Potion::from_bedrock_id(damage as i16) {
                components.set_potion_contents(potion.to_component());
            }
        }
        _ => {}
    }

    if let Ok(Value::Compound(tag)) = nbtx::from_le_bytes(&mut data.nbt_data.as_slice()) {
        translate_nbt(registries, &mapping.java_identifier, &tag, &mut components);
    }

    let count = i32::from(data.count);
    if components.is_empty() {
        GeyserItemStack::from_item_stack(java_id, count)
    } else {
        GeyserItemStack::with_data_components(java_id, count, components)
    }
}

/// Ported from: `Item.translateNbtToJava` of the items that do something in it
fn translate_nbt(
    registries: &JavaRegistryProvider,
    java_identifier: &str,
    tag: &Compound,
    components: &mut DataComponents,
) {
    match java_identifier {
        "minecraft:enchanted_book" => {
            let enchantments: Vec<_> = compounds(tag.get("ench"))
                .filter_map(|entry| {
                    let bedrock_id = number(entry.get("id"))?;
                    let mut known = registries.registry(JavaRegistries::ENCHANTMENT).entries();
                    let id = known.find(|(_, _, it)| it.bedrock_id() == bedrock_id).map(|(id, ..)| id);
                    if id.is_none() {
                        tracing::debug!("Unknown bedrock enchantment: {bedrock_id}");
                    }
                    Some(Enchantment { id: id?, level: number(entry.get("lvl")).unwrap_or(1) })
                })
                .collect();
            if !enchantments.is_empty() {
                components.put(
                    DataComponentType::StoredEnchantments,
                    DataComponentValue::Enchantments(ItemEnchantments { enchantments }),
                );
            }
        }
        "minecraft:firework_rocket" => {
            if let Some(fireworks) = fireworks_to_java(tag) {
                let fireworks = DataComponentValue::Fireworks(Box::new(fireworks));
                components.put(DataComponentType::Fireworks, fireworks);
            }
        }
        "minecraft:firework_star" => {
            let Some(Value::Compound(item)) = tag.get("FireworksItem") else { return };
            if let Some(explosion) = explosion(item) {
                components.put(
                    DataComponentType::FireworkExplosion,
                    DataComponentValue::FireworkExplosion(Box::new(explosion)),
                );
            }
        }
        // Bedrock's creative inventory does not support other patterns as of 1.20.5
        banner if banner.ends_with("_banner") && number(tag.get("Type")) == Some(1) => {
            let layers = OMINOUS_BANNER_PATTERN.iter().map(|(pattern, color)| BannerPatternLayer {
                pattern: Holder::RegistryId(
                    registries
                        .registry(JavaRegistries::BANNER_PATTERN)
                        .id(pattern.java_identifier())
                        .unwrap_or(-1),
                ),
                color_id: i32::from(color.ordinal()),
            });
            components.put(
                DataComponentType::BannerPatterns,
                DataComponentValue::BannerPatterns(layers.collect()),
            );
            // The ominous banner item in the Java creative menu just has banner patterns hidden
            // as of 1.21.5
            components.put(
                DataComponentType::TooltipDisplay,
                DataComponentValue::TooltipDisplay(Box::new(TooltipDisplay {
                    split_lines: true,
                    hide_tooltip: false,
                    hidden_components: vec![DataComponentType::BannerPatterns],
                })),
            );
            components.put(
                DataComponentType::ItemName,
                DataComponentValue::TextComponent(
                    r#"{"translate":"block.minecraft.ominous_banner"}"#.to_string(),
                ),
            );
            // Decides the color of the name
            components
                .put(DataComponentType::Rarity, DataComponentValue::Int(Rarity::Uncommon as i32));
        }
        _ => {}
    }
}

/// What the tag of a rocket says that is in it
pub fn fireworks_to_java(tag: &Compound) -> Option<Fireworks> {
    let Some(Value::Compound(fireworks)) = tag.get("Fireworks") else { return None };
    if fireworks.is_empty() {
        return None;
    }
    Some(Fireworks {
        flight_duration: number(fireworks.get("Flight")).unwrap_or(1),
        explosions: compounds(fireworks.get("Explosions")).filter_map(explosion).collect(),
    })
}

/// Ported from: `FireworkRocketItem.translateExplosionToJava`
fn explosion(tag: &Compound) -> Option<FireworkExplosion> {
    let Some(Value::ByteArray(colors)) = tag.get("FireworkColor") else { return None };
    let colors = colors
        .iter()
        .map(|color| FireworkColor::from_bedrock_id(i32::from(*color)).rgb_value())
        .collect();
    Some(FireworkExplosion {
        shape_id: 0,
        colors,
        fade_colors: Vec::new(),
        has_trail: false,
        has_twinkle: false,
    })
}

fn compounds(list: Option<&Value>) -> impl Iterator<Item = &Compound> {
    let entries = match list {
        Some(Value::List(entries)) => entries.as_slice(),
        _ => &[],
    };
    entries.iter().filter_map(|entry| match entry {
        Value::Compound(entry) => Some(entry),
        _ => None,
    })
}

fn number(value: Option<&Value>) -> Option<i32> {
    match value? {
        Value::Byte(value) => Some(i32::from(*value)),
        Value::Short(value) => Some(i32::from(*value)),
        Value::Int(value) => Some(*value),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{ItemRegistries, Registries};
    use crate::translator::item::item_name::custom_name;

    fn item_mappings() -> std::sync::Arc<ItemMappings> {
        Registries::load();
        ItemRegistries::get_default_mappings().unwrap()
    }

    fn number_tag(name: &str, value: Value) -> Compound {
        Compound::from([(name.to_string(), value)])
    }

    fn translate(java_identifier: &str, damage: i32, nbt: Option<Compound>) -> GeyserItemStack {
        let mappings = item_mappings();
        let mapping = mappings.get_by_identifier(java_identifier).unwrap();
        let mut item = ItemData::new(mapping.bedrock_runtime_id, 3, damage);
        item.block_runtime_id = mapping.bedrock_block_runtime_id.unwrap_or(0);
        if let Some(nbt) = nbt {
            item.nbt_data = crate::translator::item::item_nbt_bytes(Value::Compound(nbt));
        }
        let stack = item_data_to_java(&mappings, &JavaRegistryProvider::default(), &item);
        assert_eq!(stack.amount(), 3);
        stack
    }

    fn component(stack: &GeyserItemStack, kind: DataComponentType) -> Option<DataComponentValue> {
        stack.component_patch()?.get(kind).cloned()
    }

    #[test]
    fn every_creative_item_is_one_of_java() {
        let mappings = item_mappings();
        assert!(!mappings.creative_items().is_empty());
        let missing: Vec<_> = mappings
            .creative_items()
            .iter()
            .filter(|creative| {
                item_data_to_java(&mappings, &JavaRegistryProvider::default(), &creative.item).is_empty()
            })
            .map(|creative| (creative.item.runtime_id, creative.item.damage))
            .collect();
        // Java misses the cocoa beans as well: its mapping has a damage value, the creative item
        // has none. And the second empty map is only an item of its own on Bedrock.
        let cocoa_beans = mappings.get_by_identifier("minecraft:cocoa_beans").unwrap();
        let map = mappings.get_bedrock_definition("minecraft:empty_map").unwrap();
        assert_eq!(missing, [(cocoa_beans.bedrock_runtime_id, 0), (map, 2)]);
    }

    #[test]
    fn items_stay_what_they_are() {
        let mappings = item_mappings();
        for identifier in ["minecraft:stone", "minecraft:oak_planks", "minecraft:diamond_sword"] {
            let id = mappings.get_by_identifier(identifier).unwrap().java_id;
            let stack = translate(identifier, 0, None);
            assert_eq!(stack.java_id(), id, "{identifier}");
            assert_eq!(stack.component_patch(), None);
        }
    }

    #[test]
    fn damage_selects_the_potion() {
        let mappings = item_mappings();
        let potion = component(&translate("minecraft:potion", 5, None), DataComponentType::PotionContents);
        let expected = Potion::from_bedrock_id(5).unwrap().to_component();
        assert_eq!(potion, Some(DataComponentValue::PotionContents(Box::new(expected.clone()))));

        let arrow = translate("minecraft:arrow", 6, None);
        let tipped = mappings.get_by_identifier("minecraft:tipped_arrow").unwrap().java_id;
        assert_eq!(arrow.java_id(), tipped);
        assert_eq!(
            component(&arrow, DataComponentType::PotionContents),
            Some(DataComponentValue::PotionContents(Box::new(expected)))
        );
        assert_eq!(translate("minecraft:arrow", 0, None).component_patch(), None);
    }

    #[test]
    fn a_rocket_keeps_its_flight_and_explosions() {
        let explosion = number_tag("FireworkColor", Value::ByteArray(vec![15]));
        let fireworks = Compound::from([
            ("Flight".to_string(), Value::Byte(3)),
            ("Explosions".to_string(), Value::List(vec![Value::Compound(explosion)])),
        ]);
        let rocket = translate(
            "minecraft:firework_rocket",
            0,
            Some(number_tag("Fireworks", Value::Compound(fireworks))),
        );
        let expected = Fireworks {
            flight_duration: 3,
            explosions: vec![FireworkExplosion {
                shape_id: 0,
                colors: vec![FireworkColor::White.rgb_value()],
                fade_colors: vec![],
                has_trail: false,
                has_twinkle: false,
            }],
        };
        assert_eq!(
            component(&rocket, DataComponentType::Fireworks),
            Some(DataComponentValue::Fireworks(Box::new(expected)))
        );
    }

    /// Ported from: `BannerItemTest`
    #[test]
    fn an_ominous_banner_gets_its_patterns_and_rarity_but_no_color() {
        let banner =
            translate("minecraft:white_banner", 15, Some(number_tag("Type", Value::Int(1))));
        let rarity = DataComponentValue::Int(Rarity::Uncommon as i32);
        assert_eq!(component(&banner, DataComponentType::Rarity), Some(rarity));
        let name = r#"{"translate":"block.minecraft.ominous_banner"}"#.to_string();
        let name = DataComponentValue::TextComponent(name);
        assert_eq!(component(&banner, DataComponentType::ItemName), Some(name));
        let Some(DataComponentValue::BannerPatterns(patterns)) =
            component(&banner, DataComponentType::BannerPatterns)
        else {
            panic!("the banner has no patterns")
        };
        assert_eq!(patterns.len(), 8);

        let mappings = item_mappings();
        let mapping = mappings.get_by_identifier("minecraft:white_banner").unwrap();
        let named = |name: &str| {
            let mut components = banner.component_patch().unwrap().clone();
            components
                .put(DataComponentType::ItemName, DataComponentValue::TextComponent(name.to_string()));
            custom_name(Some(&components), &components, mapping, "en_us").unwrap()
        };
        assert_eq!(named(r#"{"text":"Ominous Banner"}"#), "§r§eOminous Banner");
        assert_eq!(named(r#"{"text":"Named Banner","color":"red"}"#), "§r§cNamed Banner");

        let ordinary = translate("minecraft:white_banner", 15, None);
        assert_eq!(component(&ordinary, DataComponentType::Rarity), None);
        assert_eq!(component(&ordinary, DataComponentType::ItemName), None);
    }
}
