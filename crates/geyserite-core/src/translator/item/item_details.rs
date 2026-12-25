//! What only some items have on Bedrock, such as the contents of a shulker box
//!
//! Ported from: org/geysermc/geyser/item/type/ArmorItem.java
//! Ported from: org/geysermc/geyser/item/type/AxolotlBucketItem.java
//! Ported from: org/geysermc/geyser/item/type/BannerItem.java
//! Ported from: org/geysermc/geyser/item/type/CompassItem.java
//! Ported from: org/geysermc/geyser/item/type/CrossbowItem.java
//! Ported from: org/geysermc/geyser/item/type/DecoratedPotItem.java
//! Ported from: org/geysermc/geyser/item/type/FireworkRocketItem.java
//! Ported from: org/geysermc/geyser/item/type/FireworkStarItem.java
//! Ported from: org/geysermc/geyser/item/type/FishingRodItem.java
//! Ported from: org/geysermc/geyser/item/type/GoatHornItem.java
//! Ported from: org/geysermc/geyser/item/type/LightItem.java
//! Ported from: org/geysermc/geyser/item/type/MapItem.java
//! Ported from: org/geysermc/geyser/item/type/OminousBottleItem.java
//! Ported from: org/geysermc/geyser/item/type/PotionItem.java
//! Ported from: org/geysermc/geyser/item/type/ShieldItem.java
//! Ported from: org/geysermc/geyser/item/type/ShulkerBoxItem.java
//! Ported from: org/geysermc/geyser/item/type/TippedArrowItem.java
//! Ported from: org/geysermc/geyser/item/type/TropicalFishBucketItem.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/item/type

use std::collections::HashMap;
use std::sync::Arc;

use geyserite_protocol_java::data::component::{
    FireworkExplosion, GlobalPos, Holder, LodestoneTracker,
};
use geyserite_protocol_java::data::{
    DataComponentType, DataComponentValue, DataComponents, ItemStackTemplate, TrimMaterialHolder,
};
use geyserite_protocol_java::packets::TrimPatternHolder;
use nbtx::Value;

use super::item_name::{container_line_name, lore_line, with_fallback_style};
use super::item_translator::{is_potion, ItemTranslator};
use super::CustomItemTranslator;
use crate::inventory::banner::OMINOUS_BANNER_PATTERN;
use crate::inventory::{GeyserInstrument, GeyserItemStack, Potion};
use crate::item::tooltip_options::TooltipOptions;
use crate::level::FireworkColor;
use crate::registry::custom_types::CustomSkull;
use crate::registry::BlockRegistries;
use crate::registry::java::{JavaRegistries, JavaRegistryProvider};
use crate::session::GeyserSession;
use crate::skin::manager::{profile_textures, resolve_profile_now};
use crate::text::MinecraftLocale;
use crate::translator::level::block::entity::pot_decorations;
use crate::translator::text::{convert_message, parse_component};

type Compound = HashMap<String, Value>;

/// The Bedrock item to use in place of the one that the Java item is mapped to
///
/// Ported from: `Item.toBedrockDefinition` of the items that do something in it
pub fn bedrock_identifier(java_identifier: &str, components: &DataComponents) -> Option<String> {
    match java_identifier {
        "minecraft:compass" => components
            .contains(DataComponentType::LodestoneTracker)
            .then(|| "minecraft:lodestone_compass".to_string()),
        "minecraft:light" => {
            let level = match components.get(DataComponentType::BlockState) {
                Some(DataComponentValue::BlockState(properties)) => properties.get("level")?,
                _ => "15",
            };
            Some(format!("minecraft:light_block_{level}"))
        }
        _ => None,
    }
}

/// The data value of an item, if it isn't the one the item is mapped to
///
/// Ported from: `Item.translateToBedrock` of the items that do something in it
pub fn data_value(
    registries: &JavaRegistryProvider,
    java_identifier: &str,
    components: &DataComponents,
) -> Option<i16> {
    let potion = || {
        let id = components.get_potion_contents()?.potion_id();
        let potion = Potion::from_java_id(id);
        if potion.is_none() {
            tracing::debug!("Unknown Java potion: {id}");
        }
        potion
    };
    match java_identifier {
        "minecraft:tipped_arrow" => Some(i16::from(potion()?.tipped_arrow_id())),
        "minecraft:ominous_bottle" => {
            Some(components.get_int(DataComponentType::OminousBottleAmplifier)? as i16)
        }
        "minecraft:goat_horn" => {
            let instrument = components.get_instrument()?;
            let id = GeyserInstrument::from_component(registries, instrument)?.bedrock_id();
            (id >= 0).then_some(id as i16)
        }
        identifier if is_potion(identifier) => Some(potion()?.bedrock_id()),
        identifier => explorer_map(identifier).filter(|data| *data != -1),
    }
}

/// Java has one item for each explorer map, Bedrock one with a data value for each. -1 for the
/// maps without one, `None` if the item isn't a map.
///
/// Ported from: `MapItem.EXPLORER_MAP_METADATA`
fn explorer_map(java_identifier: &str) -> Option<i16> {
    Some(match java_identifier.strip_prefix("minecraft:")? {
        "map" | "filled_map" => -1,
        "ocean_monument_map" => 3,
        "woodland_mansion_map" => 4,
        "buried_treasure_map" => 5,
        "snowy_village_map" => 7,
        "taiga_village_map" => 8,
        "plains_village_map" => 9,
        "savanna_village_map" => 10,
        "desert_village_map" => 11,
        "jungle_pyramid_map" => 12,
        "swamp_hut_map" => 13,
        "buried_trial_chambers_map" => 14,
        // Bedrock has one for each biome. Only the name differs, and the server sends its own for
        // the ones in loot.
        "abandoned_camp_map" => 18,
        "buried_ancient_city_map" => 23,
        "buried_mineshaft_map" => 24,
        "desert_pyramid_map" => 25,
        "warm_ocean_ruins_map" => 26,
        _ => return None,
    })
}

/// Adds the user data and the lore that only this kind of item has.
///
/// Ported from: `Item.translateComponentsToBedrock` of the items that do something in it
pub fn apply(
    session: &GeyserSession,
    java_identifier: &str,
    components: &DataComponents,
    tooltip: &dyn TooltipOptions,
    tag: &mut Compound,
    lore: &mut Vec<String>,
) {
    let locale = session.locale();
    let name = |key: &str| Value::String(MinecraftLocale::get_locale_string(key, &locale));
    match java_identifier {
        "minecraft:axolotl_bucket" => {
            // Bedrock Edition displays the properties of the axolotl. Java does not.
            // To work around this, set the custom name to the Axolotl translation and it's
            // displayed correctly
            tag.insert("AppendCustomName".into(), Value::Byte(1));
            tag.insert("CustomName".into(), name("entity.minecraft.axolotl"));
            // Boilerplate required so the nametag does not appear as "Bucket of "
            tag.insert("ColorID".into(), Value::String(String::new()));
            tag.insert("BodyID".into(), Value::String(String::new()));
        }
        "minecraft:tropical_fish_bucket" => {
            // Prevent name from appearing as "Bucket of"
            tag.insert("AppendCustomName".into(), Value::Byte(1));
            tag.insert("CustomName".into(), name("entity.minecraft.tropical_fish"));
            if tooltip.show_in_tooltip(DataComponentType::TropicalFishPattern) {
                lore.splice(0..0, tropical_fish_lore(components, &locale));
            }
        }
        "minecraft:compass" => {
            if let Some(tracker) = lodestone_tracker(components) {
                // 0 if invalid
                let handle = tracker.target.as_ref().map_or(0, |GlobalPos { dimension, x, y, z }| {
                    session.store_lodestone_position(*x, *y, *z, dimension)
                });
                tag.insert("trackingHandle".into(), Value::Int(handle));
            }
        }
        "minecraft:crossbow" => {
            let projectiles = components.get_item_stack_list(DataComponentType::ChargedProjectiles);
            if let Some(projectile) = projectiles.and_then(<[_]>::first) {
                let nbt = translated_item_nbt(session, &stack(projectile));
                tag.insert("chargedItem".into(), Value::Compound(nbt));
            }
        }
        "minecraft:decorated_pot" => {
            if let Some(DataComponentValue::PotDecorations(pot)) =
                components.get(DataComponentType::PotDecorations)
            {
                let components = session.component_cache().read();
                tag.insert("sherds".into(), pot_decorations(&session.java_registries(), &components, pot));
            }
        }
        map if explorer_map(map).is_some() => {
            if let Some(id) = components.get_int(DataComponentType::MapId) {
                tag.insert("map_uuid".into(), Value::Long(i64::from(id)));
                tag.insert("map_name_index".into(), Value::Int(id));
                tag.insert("map_display_players".into(), Value::Byte(1));
            }
        }
        "minecraft:firework_rocket" => {
            if let Some(DataComponentValue::Fireworks(fireworks)) =
                components.get(DataComponentType::Fireworks)
            {
                let explosions = fireworks.explosions.iter().map(explosion_to_bedrock);
                let nbt = Compound::from([
                    ("Flight".into(), Value::Byte(fireworks.flight_duration as i8)),
                    ("Explosions".into(), Value::List(explosions.collect())),
                ]);
                tag.insert("Fireworks".into(), Value::Compound(nbt));
                if tooltip.show_in_tooltip(DataComponentType::Fireworks) {
                    lore.extend(firework_lore(fireworks.flight_duration, &fireworks.explosions));
                }
            }
        }
        "minecraft:firework_star" => {
            if let Some(DataComponentValue::FireworkExplosion(explosion)) =
                components.get(DataComponentType::FireworkExplosion)
            {
                tag.insert("FireworksItem".into(), explosion_to_bedrock(explosion));
                if let Some(color) = color_of_star(explosion) {
                    tag.insert("customColor".into(), Value::Int(color));
                }
            }
        }
        "minecraft:goat_horn" => {
            let instrument = components
                .get_instrument()
                .filter(|_| tooltip.show_in_tooltip(DataComponentType::Instrument))
                .and_then(|instrument| GeyserInstrument::from_component(&session.java_registries(), instrument));
            if let Some(instrument) = instrument.filter(|it| it.bedrock_instrument.is_none()) {
                let description = parse_component(&instrument.description);
                let line = with_fallback_style(description, &[("color", "gray".into())]);
                lore.push(lore_line(line.into(), &locale));
            }
        }
        "minecraft:shield" => {
            banner_patterns(&session.java_registries(), components, tag);
            // Shield pattern backing color
            if let Some(color) = components.get_int(DataComponentType::BaseColor) {
                tag.insert("Base".into(), Value::Int(15 - color));
            }
        }
        banner if banner.ends_with("_banner") => {
            banner_patterns(&session.java_registries(), components, tag);
        }
        shulker_box if shulker_box.ends_with("shulker_box") => {
            let slots = match components.get(DataComponentType::Container) {
                Some(DataComponentValue::Container(slots)) => slots.as_slice(),
                _ => &[],
            };
            if !slots.is_empty() {
                let items = slots.iter().enumerate().filter_map(|(slot, item)| {
                    shulker_box_item(session, slot, item.as_ref()?, &locale)
                });
                tag.insert("Items".into(), Value::List(items.collect()));
            }
        }
        _ => {}
    }
}

/// Adds the trim of a piece of armor
///
/// Ported from: `ArmorItem.translateComponentsToBedrock`
pub fn armor_trim(components: &DataComponents, registries: &JavaRegistryProvider, tag: &mut Compound) {
    let Some(trim) = components.get_trim() else { return };
    let (TrimMaterialHolder::RegistryId(material), TrimPatternHolder::RegistryId(pattern)) =
        (&trim.material, &trim.pattern)
    else {
        tracing::debug!("Unable to translate a trim that is not in the registry: {trim:?}");
        return;
    };
    let material = registries.registry(JavaRegistries::TRIM_MATERIAL).key(*material);
    let pattern = registries.registry(JavaRegistries::TRIM_PATTERN).key(*pattern);
    let (Some(material), Some(pattern)) = (material, pattern) else {
        tracing::debug!("Unknown trim material/pattern: {trim:?}");
        return;
    };
    // Bedrock expects just the path
    let path = |key: &str| Value::String(key.split_once(':').map_or(key, |(_, path)| path).to_string());
    let trim =
        Compound::from([("Material".into(), path(material)), ("Pattern".into(), path(pattern))]);
    tag.insert("Trim".into(), Value::Compound(trim));
}

/// The custom block of a player's head, if the server owner has defined one for this skin
///
/// Ported from: `ItemTranslator.getCustomSkull`
pub fn custom_skull(components: &DataComponents) -> Option<Arc<CustomSkull>> {
    let profile = resolve_profile_now(components.get_profile()?)?;
    let skin = profile_textures(&profile)?.skin?;
    BlockRegistries::custom_skulls().get(&skin.hash().to_string())
}

/// Remembers the position of a lodestone compass for as long as the player has it.
///
/// Ported from: `LodestoneCache.cacheInventoryItem`
pub fn track_lodestone(session: &GeyserSession, item: &GeyserItemStack) {
    let tracker = item.component_patch().and_then(lodestone_tracker);
    if let Some(GlobalPos { dimension, x, y, z }) = tracker.and_then(|it| it.target.as_ref()) {
        session.cache_lodestone_inventory_item(item.net_id(), *x, *y, *z, dimension);
    }
}

fn lodestone_tracker(components: &DataComponents) -> Option<&LodestoneTracker> {
    match components.get(DataComponentType::LodestoneTracker)? {
        DataComponentValue::LodestoneTracker(tracker) => Some(tracker),
        _ => None,
    }
}

fn stack(template: &ItemStackTemplate) -> GeyserItemStack {
    GeyserItemStack::with_data_components(
        template.item_id,
        template.count,
        template.data_components.clone(),
    )
}

/// The translated item with its own tag, for the use in the tag of something else
///
/// Ported from: `BedrockItemBuilder.createItemNbt(ItemData)`
pub(crate) fn translated_item_nbt(session: &GeyserSession, item: &GeyserItemStack) -> Compound {
    let item = ItemTranslator::translate_to_bedrock(session, item);
    let mut nbt = item_nbt(&item.identifier, i32::from(item.count), item.damage);
    if let Some(Ok(user_data)) = item.nbt.map(|nbt| nbtx::from_le_bytes(&mut nbt.as_slice())) {
        nbt.insert("tag".into(), user_data);
    }
    nbt
}

/// Ported from: `BedrockItemBuilder.createItemNbt`
pub(crate) fn item_nbt(bedrock_identifier: &str, count: i32, data: i16) -> Compound {
    Compound::from([
        ("Name".into(), Value::String(bedrock_identifier.to_string())),
        ("Count".into(), Value::Byte(count as i8)),
        ("Damage".into(), Value::Short(data)),
    ])
}

fn shulker_box_item(
    session: &GeyserSession,
    slot: usize,
    template: &ItemStackTemplate,
    locale: &str,
) -> Option<Value> {
    let mapping = session.item_mappings().get_mapping(template.item_id)?;
    if mapping.java_identifier == "minecraft:air" {
        return None;
    }
    let item = stack(template);
    let components =
        item.gather_components(&mapping.java_identifier, &session.component_cache().read());

    // Without a change of the server it can't be a custom item, and the client knows the name
    let is_changed = !template.data_components.is_empty();
    let custom = is_changed
        .then(|| CustomItemTranslator::get_custom_item(session, &item, &components, mapping))
        .flatten();

    // Final item tag to add to the list
    let mut nbt = if let Some(custom) = custom {
        item_nbt(&custom.definition.bedrock_identifier().to_string(), template.count, 0)
    } else {
        // Manual checks for potions/tipped arrows
        let identifier = mapping.java_identifier.as_str();
        let has_potion = is_potion(identifier)
            || matches!(identifier, "minecraft:arrow" | "minecraft:tipped_arrow");
        let potion = components
            .get_potion_contents()
            .filter(|_| has_potion)
            .and_then(|contents| Potion::from_java_id(contents.potion_id()));
        let data = potion.map_or(mapping.bedrock_data as i16, Potion::bedrock_id);
        item_nbt(&mapping.bedrock_identifier, template.count, data)
    };
    nbt.insert("Slot".into(), Value::Byte(slot as i8));
    nbt.insert("WasPickedUp".into(), Value::Byte(0)); // ??? TODO might not be needed

    // Only the display name is what we have interest in, so just translate that if relevant
    let name = is_changed
        .then(|| container_line_name(&template.data_components, &components, mapping, locale))
        .flatten();
    if let Some(name) = name {
        let display = Compound::from([("Name".into(), Value::String(name))]);
        let tag = Compound::from([("display".into(), Value::Compound(display))]);
        nbt.insert("tag".into(), Value::Compound(tag));
    }
    Some(Value::Compound(nbt))
}

/// Ported from: `BannerItem.convertBannerPattern`
fn banner_patterns(registries: &JavaRegistryProvider, components: &DataComponents, tag: &mut Compound) {
    let Some(DataComponentValue::BannerPatterns(layers)) =
        components.get(DataComponentType::BannerPatterns)
    else {
        return;
    };
    let layers: Vec<_> = layers
        .iter()
        .map(|layer| {
            let pattern = match layer.pattern {
                Holder::RegistryId(id) => registries.registry(JavaRegistries::BANNER_PATTERN).get(id),
                Holder::Custom(_) => None,
            };
            (pattern.copied(), layer.color_id)
        })
        .collect();
    let ominous = layers.len() == OMINOUS_BANNER_PATTERN.len()
        && layers.iter().zip(OMINOUS_BANNER_PATTERN).all(|(layer, (pattern, color))| {
            *layer == (Some(*pattern), i32::from(color.ordinal()))
        });
    if ominous {
        tag.insert("Type".into(), Value::Int(1));
        return;
    }
    let patterns = layers.into_iter().filter_map(|(pattern, color)| {
        Some(Value::Compound(Compound::from([
            ("Pattern".into(), Value::String(pattern?.bedrock_identifier().to_string())),
            ("Color".into(), Value::Int(15 - color)),
        ])))
    });
    tag.insert("Patterns".into(), Value::List(patterns.collect()));
}

/// Ported from: `FireworkRocketItem.translateExplosionToBedrock`
fn explosion_to_bedrock(explosion: &FireworkExplosion) -> Value {
    let colors = |colors: &[i32]| {
        Value::ByteArray(colors.iter().map(|color| FireworkColor::from_java_rgb(*color)).collect())
    };
    Value::Compound(Compound::from([
        ("FireworkType".into(), Value::Byte(explosion.shape_id as i8)),
        ("FireworkColor".into(), colors(&explosion.colors)),
        ("FireworkFade".into(), colors(&explosion.fade_colors)),
        ("FireworkTrail".into(), Value::Byte(i8::from(explosion.has_trail))),
        ("FireworkFlicker".into(), Value::Byte(i8::from(explosion.has_twinkle))),
    ]))
}

/// Mostly replicates Java's own rendering code, as Java determines the final firework star
/// color client-side while Bedrock determines it server-side.
fn color_of_star(explosion: &FireworkExplosion) -> Option<i32> {
    let colors = &explosion.colors;
    let count = i32::try_from(colors.len()).ok().filter(|count| *count > 0)?;
    let average =
        |shift: i32| colors.iter().map(|color| (color >> shift) & 255).sum::<i32>() / count;
    Some(average(16) << 16 | average(8) << 8 | average(0))
}

/// The explosions are not visible on their own, due to this being a data driven item.
fn firework_lore(flight: i32, explosions: &[FireworkExplosion]) -> Vec<String> {
    let mut lore = vec![with_translation(&["§r", "item.fireworks.flight", &format!(" {flight}")])];
    let colors = |prefix: &[&str], colors: &[i32]| {
        let mut line: Vec<_> = prefix.iter().map(|part| part.to_string()).collect();
        for color in colors {
            let color = FireworkColor::from_bedrock_id(FireworkColor::from_java_rgb(*color).into());
            line.push(format!("item.fireworksCharge.{}", color.name()));
            line.push(" ".to_string());
        }
        with_translation(&line.iter().map(String::as_str).collect::<Vec<_>>())
    };
    for explosion in explosions {
        let shape = format!("item.fireworksCharge.type.{}", explosion.shape_id);
        lore.push(with_translation(&["§r  ", &shape]));
        if !explosion.colors.is_empty() {
            lore.push(colors(&["§r  "], &explosion.colors));
        }
        if !explosion.fade_colors.is_empty() {
            lore.push(colors(
                &["§r  ", "item.fireworksCharge.fadeTo", " "],
                &explosion.fade_colors,
            ));
        }
        if explosion.has_trail {
            lore.push(with_translation(&["§r  ", "item.fireworksCharge.trail"]));
        }
        if explosion.has_twinkle {
            lore.push(with_translation(&["§r  ", "item.fireworksCharge.flicker"]));
        }
    }
    lore
}

/// Lets the client translate the parts that are keys of its own.
///
/// Ported from: `FireworkRocketItem.withTranslation`
fn with_translation(parts: &[&str]) -> String {
    let parts: Vec<_> = parts.iter().map(|part| serde_json::json!({ "translate": part })).collect();
    serde_json::json!({ "rawtext": parts }).to_string()
}

/// Java's client side lore
///
/// Ported from: `TropicalFishBucketItem.translateComponentsToBedrock`
fn tropical_fish_lore(components: &DataComponents, locale: &str) -> Vec<String> {
    let pattern = components.get_int(DataComponentType::TropicalFishPattern);
    let base_color = components.get_int(DataComponentType::TropicalFishBaseColor);
    let pattern_color = components.get_int(DataComponentType::TropicalFishPatternColor);
    let colors = base_color.zip(pattern_color);
    if pattern.is_none() && colors.is_none() {
        return Vec::new();
    }
    let line = |json: String| convert_message(&json, locale);

    let variant = (pattern.unwrap_or(0) & 0xFFFF)
        | (base_color.unwrap_or(0) & 0xFF) << 16
        | (pattern_color.unwrap_or(0) & 0xFF) << 24;
    if let Some(id) = PREDEFINED_FISH.iter().position(|predefined| *predefined == variant) {
        return vec![line(format!(
            r#"{{"translate":"entity.minecraft.tropical_fish.predefined.{id}","color":"gray","italic":true}}"#
        ))];
    }
    let shape = (variant & 0xFF).min(1);
    let pattern = ((variant >> 8) & 0xFF).min(5);
    let kind = FISH_PATTERNS[(6 * shape + pattern) as usize];
    let mut lore = vec![line(format!(
        r#"{{"translate":"entity.minecraft.tropical_fish.type.{kind}","color":"gray","italic":true}}"#
    ))];
    let color = |id: i32| usize::try_from(id).ok().and_then(|id| FISH_COLORS.get(id));
    if let Some((base, pattern)) = colors.and_then(|(a, b)| color(a).zip(color(b))) {
        let second = if base == pattern {
            String::new()
        } else {
            format!(r#","extra":[{{"text":", "}},{{"translate":"color.minecraft.{pattern}"}}]"#)
        };
        lore.push(line(format!(
            r#"{{"translate":"color.minecraft.{base}","color":"gray","italic":true{second}}}"#
        )));
    }
    lore
}

/// The variants that are given special names
///
/// Ported from: `TropicalFishEntity.PREDEFINED_VARIANTS`
const PREDEFINED_FISH: [i32; 22] = [
    117506305, 117899265, 185008129, 117441793, 118161664, 65536, 50726144, 67764993, 234882305,
    67110144, 117441025, 16778497, 101253888, 50660352, 918529, 235340288, 918273, 67108865, 917504,
    459008, 67699456, 67371009,
];

/// Ported from: `TropicalFishEntity.VARIANT_NAMES`
const FISH_PATTERNS: [&str; 12] = [
    "kob", "sunstreak", "snooper", "dasher", "brinely", "spotty", "flopper", "stripey", "glitter",
    "blockfish", "betty", "clayfish",
];

/// Ported from: `TropicalFishEntity.COLOR_NAMES`
const FISH_COLORS: [&str; 16] = [
    "white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray", "light_gray",
    "cyan", "purple", "blue", "brown", "green", "red", "black",
];

#[cfg(test)]
mod tests {
    use super::*;
    use geyserite_protocol_java::data::component::BannerPatternLayer;
    use geyserite_protocol_java::data::{InstrumentHolder, PotionContents};

    fn with(component: DataComponentType, value: DataComponentValue) -> DataComponents {
        let mut components = DataComponents::new();
        components.put(component, value);
        components
    }

    fn data(java_identifier: &str, components: &DataComponents) -> Option<i16> {
        data_value(&JavaRegistryProvider::default(), java_identifier, components)
    }

    #[test]
    fn potions_have_their_kind_as_data_value() {
        let mut components = DataComponents::new();
        components.set_potion_contents(PotionContents::new(24));
        components.set_damage(999);
        let healing = Potion::Healing.bedrock_id();
        assert_eq!(data("minecraft:splash_potion", &components), Some(healing));
        assert_eq!(data("minecraft:tipped_arrow", &components), Some(healing + 1));
        assert_eq!(data("minecraft:diamond_sword", &components), None);
        components.set_potion_contents(PotionContents::new(9999));
        assert_eq!(data("minecraft:potion", &components), None);
    }

    #[test]
    fn some_bottles_have_a_data_value() {
        let bottle = with(DataComponentType::OminousBottleAmplifier, DataComponentValue::Int(4));
        assert_eq!(data("minecraft:ominous_bottle", &bottle), Some(4));
        // An instrument that the registry doesn't have
        let holder = DataComponentValue::Instrument(InstrumentHolder::RegistryId(3));
        assert_eq!(data("minecraft:goat_horn", &with(DataComponentType::Instrument, holder)), None);
    }

    #[test]
    fn some_items_become_another_one() {
        let none = DataComponents::new();
        let level = |level: &str| {
            let properties = [("level".to_string(), level.to_string())].into();
            let state =
                with(DataComponentType::BlockState, DataComponentValue::BlockState(properties));
            bedrock_identifier("minecraft:light", &state)
        };
        assert_eq!(level("7").unwrap(), "minecraft:light_block_7");
        assert_eq!(
            bedrock_identifier("minecraft:light", &none).unwrap(),
            "minecraft:light_block_15"
        );
        assert_eq!(bedrock_identifier("minecraft:compass", &none), None);
        let tracker =
            DataComponentValue::LodestoneTracker(LodestoneTracker { target: None, tracked: true });
        let compass = with(DataComponentType::LodestoneTracker, tracker);
        assert_eq!(
            bedrock_identifier("minecraft:compass", &compass).unwrap(),
            "minecraft:lodestone_compass"
        );
    }

    #[test]
    fn rockets_tell_what_they_do_in_their_lore() {
        // A red ball that fades to blue and has a trail
        let explosion = FireworkExplosion {
            shape_id: 1,
            colors: vec![0xB3312C],
            fade_colors: vec![0x253392],
            has_trail: true,
            has_twinkle: false,
        };
        let Value::Compound(nbt) = explosion_to_bedrock(&explosion) else { panic!() };
        assert_eq!(nbt["FireworkColor"], Value::ByteArray(vec![1]));
        assert_eq!(nbt["FireworkFade"], Value::ByteArray(vec![4]));
        assert_eq!(nbt["FireworkTrail"], Value::Byte(1));
        assert_eq!(color_of_star(&explosion), Some(0xB3312C));

        let lore = firework_lore(2, &[explosion]);
        assert_eq!(lore.len(), 5);
        assert_eq!(
            lore[0],
            r#"{"rawtext":[{"translate":"§r"},{"translate":"item.fireworks.flight"},{"translate":" 2"}]}"#
        );
        assert!(lore[2].contains("item.fireworksCharge.red"));
        assert!(lore[3].contains("fadeTo") && lore[3].contains("item.fireworksCharge.blue"));
    }

    #[test]
    fn fish_have_the_lore_that_the_java_client_adds() {
        assert!(tropical_fish_lore(&DataComponents::new(), "en_us").is_empty());
        let mut fish = DataComponents::new();
        // Clownfish
        fish.put(DataComponentType::TropicalFishPattern, DataComponentValue::Int(1));
        fish.put(DataComponentType::TropicalFishBaseColor, DataComponentValue::Int(1));
        fish.put(DataComponentType::TropicalFishPatternColor, DataComponentValue::Int(0));
        assert_eq!(tropical_fish_lore(&fish, "en_us").len(), 2);
        fish.put(DataComponentType::TropicalFishPattern, DataComponentValue::Int(0));
        assert_eq!(tropical_fish_lore(&fish, "en_us").len(), 1, "65536 has a name of its own");
    }

    #[test]
    fn banners_keep_the_patterns_that_bedrock_knows() {
        let layer = BannerPatternLayer { pattern: Holder::RegistryId(3), color_id: 14 };
        let components = with(
            DataComponentType::BannerPatterns,
            DataComponentValue::BannerPatterns(vec![layer]),
        );
        let mut tag = Compound::new();
        banner_patterns(&JavaRegistryProvider::default(), &components, &mut tag);
        assert_eq!(tag["Patterns"], Value::List(vec![]));

        let mut tag = Compound::new();
        banner_patterns(&JavaRegistryProvider::default(), &DataComponents::new(), &mut tag);
        assert!(tag.is_empty());
    }

    #[test]
    fn explorer_maps_are_one_item_with_a_data_value() {
        let none = DataComponents::new();
        assert_eq!(data("minecraft:ocean_monument_map", &none), Some(3));
        assert_eq!(data("minecraft:warm_ocean_ruins_map", &none), Some(26));
        assert_eq!(data("minecraft:filled_map", &none), None);
        assert_eq!(data("minecraft:map", &none), None);

        // None is missing: a new one would have the look of an ordinary map
        crate::registry::Registries::load();
        let mappings = crate::registry::ItemRegistries::get_default_mappings().unwrap();
        let maps: Vec<_> = mappings
            .iter()
            .map(|mapping| mapping.java_identifier.as_str())
            .filter(|identifier| identifier.ends_with("_map"))
            .collect();
        assert_eq!(maps.len(), 17);
        assert!(maps.iter().all(|map| explorer_map(map).is_some()), "{maps:?}");
    }

    #[test]
    fn trims_need_a_material_and_a_pattern_of_the_registries() {
        use crate::session::cache::registry::JavaRegistryTagCache;
        use geyserite_protocol_java::data::{ArmorTrim, TrimMaterial};
        use geyserite_protocol_java::packets::TrimPattern;

        let cache = JavaRegistryTagCache::default();
        let empty = || Some(Value::Compound(Compound::new()));
        cache.set_for_test(&[
            ("minecraft:trim_material", &[("minecraft:iron", empty()), ("minecraft:amethyst", empty())]),
            ("minecraft:trim_pattern", &[("civilization:frost_trim", empty())]),
        ]);
        let registries = cache.get();
        let trim = |material, pattern| {
            let mut components = DataComponents::new();
            components.set_trim(ArmorTrim { material, pattern });
            let mut tag = Compound::new();
            armor_trim(&components, &registries, &mut tag);
            tag.remove("Trim")
        };
        let (material, pattern) = (TrimMaterialHolder::RegistryId, TrimPatternHolder::RegistryId);
        let expected = Compound::from([
            ("Material".into(), Value::String("amethyst".into())),
            ("Pattern".into(), Value::String("frost_trim".into())),
        ]);
        assert_eq!(trim(material(1), pattern(0)), Some(Value::Compound(expected)));
        assert_eq!(trim(material(999), pattern(0)), None);
        assert_eq!(trim(material(1), pattern(999)), None);
        let custom = TrimMaterial { palette_id: "custom".into(), description: String::new() };
        assert_eq!(trim(TrimMaterialHolder::Custom(custom), pattern(0)), None);
        let custom =
            TrimPattern { asset_id: "custom".into(), description: String::new(), decal: false };
        assert_eq!(trim(material(1), TrimPatternHolder::Custom(custom)), None);
    }
}
