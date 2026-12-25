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
use bytes::{BufMut, BytesMut};
use geyserite_protocol_java::data::{
    DataComponentType, DataComponentValue, DataComponents, Enchantment, InstrumentHolder,
    ItemEnchantments, TooltipDisplay,
};
use geyserite_protocol_java::packet::write_varint;
use nbtx::Value;

use crate::inventory::banner::OMINOUS_BANNER_PATTERN;
use crate::inventory::{GeyserInstrument, GeyserItemStack, Potion};
use crate::item::types::PotionItem;
use crate::level::FireworkColor;
use crate::session::cache::RegistryCache;
use crate::translator::item::ItemMappings;

type Compound = HashMap<String, Value>;

/// Ported from: `ItemTranslator.translateToJava` and the methods of the same name of each item
pub fn item_data_to_java(
    mappings: &ItemMappings,
    registries: &RegistryCache,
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
            DataComponentValue::Instrument(InstrumentHolder::RegistryId(
                GeyserInstrument::bedrock_id_to_java_in(registries, damage),
            )),
        ),
        identifier if PotionItem::is_potion_item(identifier) => {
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
    registries: &RegistryCache,
    java_identifier: &str,
    tag: &Compound,
    components: &mut DataComponents,
) {
    match java_identifier {
        "minecraft:enchanted_book" => {
            let enchantments: Vec<_> = compounds(tag.get("ench"))
                .filter_map(|entry| {
                    let bedrock_id = number(entry.get("id"))?;
                    let id = registries.java_enchantment_id(bedrock_id);
                    if id.is_none() {
                        tracing::debug!("Unknown bedrock enchantment: {bedrock_id}");
                    }
                    Some(Enchantment { id: id?, level: number(entry.get("lvl")).unwrap_or(1) })
                })
                .collect();
            if !enchantments.is_empty() {
                components.put(
                    DataComponentType::StoredEnchantments,
                    DataComponentValue::Enchantments(ItemEnchantments {
                        enchantments,
                        show_in_tooltip: true,
                    }),
                );
            }
        }
        "minecraft:firework_rocket" => {
            let Some(Value::Compound(fireworks)) = tag.get("Fireworks") else { return };
            if fireworks.is_empty() {
                return;
            }
            let explosions: Vec<_> =
                compounds(fireworks.get("Explosions")).filter_map(explosion).collect();
            let mut value = BytesMut::new();
            write_varint(&mut value, number(fireworks.get("Flight")).unwrap_or(1));
            write_varint(&mut value, explosions.len() as i32);
            for explosion in explosions {
                value.put_slice(&explosion);
            }
            components
                .put(DataComponentType::Fireworks, DataComponentValue::Raw(value.to_vec()));
        }
        "minecraft:firework_star" => {
            let Some(Value::Compound(item)) = tag.get("FireworksItem") else { return };
            if let Some(explosion) = explosion(item) {
                components.put(
                    DataComponentType::FireworkExplosion,
                    DataComponentValue::Raw(explosion.to_vec()),
                );
            }
        }
        // Bedrock's creative inventory does not support other patterns as of 1.20.5
        banner if banner.ends_with("_banner") && number(tag.get("Type")) == Some(1) => {
            let mut layers = BytesMut::new();
            write_varint(&mut layers, OMINOUS_BANNER_PATTERN.len() as i32);
            for (pattern, color) in OMINOUS_BANNER_PATTERN {
                let id = registries
                    .variant_registry_id("minecraft:banner_pattern", pattern.java_identifier())
                    .unwrap_or(-1);
                write_varint(&mut layers, id + 1);
                write_varint(&mut layers, *color as i32);
            }
            components
                .put(DataComponentType::BannerPatterns, DataComponentValue::Raw(layers.to_vec()));
            // The ominous banner item in the Java creative menu just has banner patterns hidden
            // as of 1.21.5
            components.put(
                DataComponentType::TooltipDisplay,
                DataComponentValue::TooltipDisplay(TooltipDisplay {
                    split_lines: true,
                    hide_tooltip: false,
                    hidden_components: vec![DataComponentType::BannerPatterns],
                }),
            );
            components.put(
                DataComponentType::ItemName,
                DataComponentValue::TextComponent(
                    r##"{"translate":"block.minecraft.ominous_banner","color":"#ffaa00"}"##
                        .to_string(),
                ),
            );
        }
        _ => {}
    }
}

/// The value of a firework explosion as Java reads it
///
/// Ported from: `FireworkRocketItem.translateExplosionToJava`, `ItemTypes.writeFireworkExplosion`
fn explosion(tag: &Compound) -> Option<BytesMut> {
    let Some(Value::ByteArray(bedrock_colors)) = tag.get("FireworkColor") else { return None };
    let mut value = BytesMut::new();
    write_varint(&mut value, 0); // shape
    write_varint(&mut value, bedrock_colors.len() as i32);
    for color in bedrock_colors {
        value.put_i32(FireworkColor::from_bedrock_id(i32::from(*color)).rgb_value());
    }
    write_varint(&mut value, 0); // fade colors
    value.put_u8(0); // trail
    value.put_u8(0); // twinkle
    Some(value)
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
    use crate::registry::populator::item::populate_item_mappings;
    use crate::registry::Registries;

    fn number_tag(name: &str, value: Value) -> Compound {
        Compound::from([(name.to_string(), value)])
    }

    fn translate(java_identifier: &str, damage: i32, nbt: Option<Compound>) -> GeyserItemStack {
        let mappings = populate_item_mappings().unwrap();
        let mapping = mappings.get_by_identifier(java_identifier).unwrap();
        let mut item = ItemData::new(mapping.bedrock_runtime_id, 3, damage);
        item.block_runtime_id = mapping.bedrock_block_runtime_id.unwrap_or(0);
        if let Some(nbt) = nbt {
            item.nbt_data = crate::translator::item::item_nbt_bytes(Value::Compound(nbt));
        }
        let stack = item_data_to_java(&mappings, &RegistryCache::new(), &item);
        assert_eq!(stack.amount(), 3);
        stack
    }

    fn component(stack: &GeyserItemStack, kind: DataComponentType) -> Option<DataComponentValue> {
        stack.component_patch()?.get(kind).cloned()
    }

    #[test]
    fn every_creative_item_is_one_of_java() {
        Registries::load();
        let mappings = populate_item_mappings().unwrap();
        assert!(!mappings.creative_items().is_empty());
        let missing: Vec<_> = mappings
            .creative_items()
            .iter()
            .filter(|creative| {
                item_data_to_java(&mappings, &RegistryCache::new(), &creative.item).is_empty()
            })
            .map(|creative| (creative.item.runtime_id, creative.item.damage))
            .collect();
        // Java misses the cocoa beans as well: its mapping has a damage value, the creative item
        // has none
        let cocoa_beans = mappings.get_by_identifier("minecraft:cocoa_beans").unwrap();
        assert_eq!(missing, [(cocoa_beans.bedrock_runtime_id, 0)]);
    }

    #[test]
    fn items_stay_what_they_are() {
        let mappings = populate_item_mappings().unwrap();
        for identifier in ["minecraft:stone", "minecraft:oak_planks", "minecraft:diamond_sword"] {
            let id = mappings.get_by_identifier(identifier).unwrap().java_id;
            let stack = translate(identifier, 0, None);
            assert_eq!(stack.java_id(), id, "{identifier}");
            assert_eq!(stack.component_patch(), None);
        }
    }

    #[test]
    fn damage_selects_the_potion() {
        let mappings = populate_item_mappings().unwrap();
        let potion = component(&translate("minecraft:potion", 5, None), DataComponentType::PotionContents);
        let expected = Potion::from_bedrock_id(5).unwrap().to_component();
        assert_eq!(potion, Some(DataComponentValue::PotionContents(expected.clone())));

        let arrow = translate("minecraft:arrow", 6, None);
        let tipped = mappings.get_by_identifier("minecraft:tipped_arrow").unwrap().java_id;
        assert_eq!(arrow.java_id(), tipped);
        assert_eq!(
            component(&arrow, DataComponentType::PotionContents),
            Some(DataComponentValue::PotionContents(expected))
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
        let white = FireworkColor::White.rgb_value().to_be_bytes();
        let mut expected = vec![3, 1, 0, 1];
        expected.extend(white);
        expected.extend([0, 0, 0]);
        assert_eq!(
            component(&rocket, DataComponentType::Fireworks),
            Some(DataComponentValue::Raw(expected))
        );
    }

    #[test]
    fn an_ominous_banner_gets_its_name_and_patterns() {
        let banner = translate(
            "minecraft:white_banner",
            15,
            Some(number_tag("Type", Value::Int(1))),
        );
        for kind in [
            DataComponentType::BannerPatterns,
            DataComponentType::TooltipDisplay,
            DataComponentType::ItemName,
        ] {
            assert!(component(&banner, kind).is_some(), "{kind:?}");
        }
    }
}
