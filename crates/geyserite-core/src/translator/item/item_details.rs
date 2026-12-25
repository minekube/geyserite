//! What only some items have on Bedrock, such as the contents of a shulker box
//!
//! Ported from: org/geysermc/geyser/item/type/AxolotlBucketItem.java
//! Ported from: org/geysermc/geyser/item/type/BannerItem.java
//! Ported from: org/geysermc/geyser/item/type/CompassItem.java
//! Ported from: org/geysermc/geyser/item/type/CrossbowItem.java
//! Ported from: org/geysermc/geyser/item/type/DecoratedPotItem.java
//! Ported from: org/geysermc/geyser/item/type/FilledMapItem.java
//! Ported from: org/geysermc/geyser/item/type/FireworkRocketItem.java
//! Ported from: org/geysermc/geyser/item/type/FireworkStarItem.java
//! Ported from: org/geysermc/geyser/item/type/FishingRodItem.java
//! Ported from: org/geysermc/geyser/item/type/GoatHornItem.java
//! Ported from: org/geysermc/geyser/item/type/LightItem.java
//! Ported from: org/geysermc/geyser/item/type/MapItem.java
//! Ported from: org/geysermc/geyser/item/type/OminousBottleItem.java
//! Ported from: org/geysermc/geyser/item/type/PlayerHeadItem.java
//! Ported from: org/geysermc/geyser/item/type/PotionItem.java
//! Ported from: org/geysermc/geyser/item/type/ShieldItem.java
//! Ported from: org/geysermc/geyser/item/type/ShulkerBoxItem.java
//! Ported from: org/geysermc/geyser/item/type/TippedArrowItem.java
//! Ported from: org/geysermc/geyser/item/type/TropicalFishBucketItem.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/item/type

use std::collections::HashMap;

use bytes::{Buf, Bytes};
use geyserite_protocol_java::data::{
    read_container, DataComponentType, DataComponentValue, DataComponents, ItemStackTemplate,
};
use geyserite_protocol_java::packet::{read_string, read_varint};
use nbtx::Value;

use super::item_translator::{custom_name, ItemTranslator};
use crate::inventory::banner::OMINOUS_BANNER_PATTERN;
use crate::inventory::{BannerPattern, GeyserInstrument, GeyserItemStack, Potion};
use crate::item::tooltip_options::TooltipOptions;
use crate::item::types::PotionItem;
use crate::item::Rarity;
use crate::level::FireworkColor;
use crate::session::cache::RegistryCache;
use crate::session::GeyserSession;
use crate::text::MinecraftLocale;
use crate::translator::text::convert_message;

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
            let level = match raw(components, DataComponentType::BlockState) {
                Some(value) => block_state_level(value)?,
                None => "15".to_string(),
            };
            Some(format!("minecraft:light_block_{level}"))
        }
        _ => None,
    }
}

fn block_state_level(mut value: Bytes) -> Option<String> {
    let count = read_varint(&mut value).ok()?;
    for _ in 0..count {
        let name = read_string(&mut value).ok()?;
        let property = read_string(&mut value).ok()?;
        if name == "level" {
            return Some(property);
        }
    }
    None
}

/// The data value of an item, if it isn't the one the item is mapped to
///
/// Ported from: `Item.translateToBedrock` of the items that do something in it
pub fn data_value(
    registries: &RegistryCache,
    locale: &str,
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
            let id = GeyserInstrument::resolve_component(registries, locale, instrument)
                .bedrock_id();
            (id >= 0).then_some(id as i16)
        }
        // Java Edition allows any color; Bedrock only allows some.
        // So let's take what colors we can get
        "minecraft:filled_map" => match components.get_int(DataComponentType::MapColor)? {
            3830373 => Some(3),   // Ocean Monument
            5393476 => Some(4),   // Woodland explorer
            12741452 => Some(14), // Trial Chamber
            _ => None,
        },
        identifier if PotionItem::is_potion_item(identifier) => Some(potion()?.bedrock_id()),
        _ => None,
    }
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
            if let Some(tracker) = raw(components, DataComponentType::LodestoneTracker) {
                // 0 if invalid
                let handle = lodestone_position(tracker).map_or(0, |(x, y, z, dimension)| {
                    session.store_lodestone_position(x, y, z, &dimension)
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
            let sherds = raw(components, DataComponentType::PotDecorations).and_then(numbers);
            if let Some(sherds) = sherds {
                let sherds = sherds.into_iter().map(|item| {
                    let mapping = session.item_mappings().get_mapping(item);
                    let identifier = mapping.map_or("minecraft:air", |it| &it.bedrock_identifier);
                    Value::String(identifier.to_string())
                });
                tag.insert("sherds".into(), Value::List(sherds.collect()));
            }
        }
        "minecraft:filled_map" => {
            if let Some(id) = components.get_int(DataComponentType::MapId) {
                tag.insert("map_uuid".into(), Value::Long(i64::from(id)));
                tag.insert("map_name_index".into(), Value::Int(id));
                tag.insert("map_display_players".into(), Value::Byte(1));
            }
        }
        "minecraft:firework_rocket" => {
            let fireworks = raw(components, DataComponentType::Fireworks).and_then(fireworks);
            if let Some((flight, explosions)) = fireworks {
                let nbt = Compound::from([
                    ("Flight".into(), Value::Byte(flight as i8)),
                    (
                        "Explosions".into(),
                        Value::List(explosions.iter().map(Explosion::to_bedrock).collect()),
                    ),
                ]);
                tag.insert("Fireworks".into(), Value::Compound(nbt));
                if tooltip.show_in_tooltip(DataComponentType::Fireworks) {
                    lore.extend(firework_lore(flight, &explosions));
                }
            }
        }
        "minecraft:firework_star" => {
            let explosion = raw(components, DataComponentType::FireworkExplosion)
                .and_then(|mut value| Explosion::read(&mut value));
            if let Some(explosion) = explosion {
                tag.insert("FireworksItem".into(), explosion.to_bedrock());
                if let Some(color) = explosion.color_of_star() {
                    tag.insert("customColor".into(), Value::Int(color));
                }
            }
        }
        "minecraft:goat_horn" => {
            let instrument = components
                .get_instrument()
                .filter(|_| tooltip.show_in_tooltip(DataComponentType::Instrument))
                .map(|instrument| GeyserInstrument::from_component(session, instrument));
            if let Some(instrument) = instrument.filter(|it| it.bedrock_instrument.is_none()) {
                lore.push(instrument.description);
            }
        }
        "minecraft:shield" => {
            banner_patterns(&session.registry_cache().read(), components, tag);
            // Shield pattern backing color
            if let Some(color) = components.get_int(DataComponentType::BaseColor) {
                tag.insert("Base".into(), Value::Int(15 - color));
            }
        }
        banner if banner.ends_with("_banner") => {
            banner_patterns(&session.registry_cache().read(), components, tag);
        }
        shulker_box if shulker_box.ends_with("shulker_box") => {
            let slots = raw(components, DataComponentType::Container)
                .and_then(|value| read_container(value).ok())
                .filter(|slots| !slots.is_empty());
            if let Some(slots) = slots {
                let items = slots.iter().enumerate().filter_map(|(slot, item)| {
                    shulker_box_item(session, slot, item.as_ref()?, &locale)
                });
                tag.insert("Items".into(), Value::List(items.collect()));
            }
        }
        _ => {}
    }
}

/// The name of a player's head
///
/// Ported from: `PlayerHeadItem.translateComponentsToBedrock`
pub fn head_name(components: &DataComponents, locale: &str) -> Option<String> {
    let profile = components.get_profile()?;
    // Only the ones that need no requests to find out who it is
    if profile.dynamic
        && profile.properties.is_empty()
        && (profile.name.is_some() || profile.uuid.is_some())
    {
        return None;
    }
    // Use the correct color, determined by the rarity of the item
    let rarity = components.get_int(DataComponentType::Rarity).unwrap_or(0);
    let name = MinecraftLocale::get_locale_string("block.minecraft.player_head.named", locale)
        .replace("%s", profile.name.as_deref().unwrap_or_default());
    Some(format!("§r§{}{name}", Rarity::from_id(rarity).color()))
}

/// Remembers the position of a lodestone compass for as long as the player has it.
///
/// Ported from: `LodestoneCache.cacheInventoryItem`
pub fn track_lodestone(session: &GeyserSession, item: &GeyserItemStack) {
    let tracker = item
        .component_patch()
        .and_then(|components| raw(components, DataComponentType::LodestoneTracker))
        .and_then(lodestone_position);
    if let Some((x, y, z, dimension)) = tracker {
        session.cache_lodestone_inventory_item(item.net_id(), x, y, z, &dimension);
    }
}

/// The bytes of a component that isn't decoded, as nothing else needs its value
fn raw(components: &DataComponents, component: DataComponentType) -> Option<Bytes> {
    match components.get(component)? {
        DataComponentValue::Raw(value) => Some(Bytes::copy_from_slice(value)),
        _ => None,
    }
}

fn numbers(mut value: Bytes) -> Option<Vec<i32>> {
    let count = read_varint(&mut value).ok()?;
    (0..count).map(|_| read_varint(&mut value).ok()).collect()
}

/// Ported from: `ItemTypes.readLodestoneTarget`
fn lodestone_position(mut tracker: Bytes) -> Option<(i32, i32, i32, String)> {
    if tracker.try_get_u8().ok()? == 0 {
        return None;
    }
    let dimension = read_string(&mut tracker).ok()?;
    let position = tracker.try_get_i64().ok()?;
    let (x, y, z) = (position >> 38, position << 52 >> 52, position << 26 >> 38);
    Some((x as i32, y as i32, z as i32, dimension))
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

    // Manual checks for potions/tipped arrows
    let identifier = mapping.java_identifier.as_str();
    let has_potion = PotionItem::is_potion_item(identifier) || identifier.ends_with("arrow");
    let potion = components
        .get_potion_contents()
        .filter(|_| has_potion)
        .and_then(|contents| Potion::from_java_id(contents.potion_id()));
    let data = potion.map_or(mapping.bedrock_data as i16, Potion::bedrock_id);

    // Final item tag to add to the list
    let mut nbt = item_nbt(&mapping.bedrock_identifier, template.count, data);
    nbt.insert("Slot".into(), Value::Byte(slot as i8));
    nbt.insert("WasPickedUp".into(), Value::Byte(0)); // ??? TODO might not be needed

    // Only the display name is what we have interest in, so just translate that if relevant
    if let Some(mut name) = custom_name(Some(&components), mapping, '7', true, locale) {
        // Fix count display (e.g., x16) with incorrect color due to some items with colored names
        if name.contains('§') {
            name.push_str("§r§7");
        }
        let display = Compound::from([("Name".into(), Value::String(name))]);
        let tag = Compound::from([("display".into(), Value::Compound(display))]);
        nbt.insert("tag".into(), Value::Compound(tag));
    }
    Some(Value::Compound(nbt))
}

/// Ported from: `BannerItem.convertBannerPattern`
fn banner_patterns(registries: &RegistryCache, components: &DataComponents, tag: &mut Compound) {
    let Some(layers) = raw(components, DataComponentType::BannerPatterns).and_then(banner_layers)
    else {
        return;
    };
    let layers: Vec<_> = layers
        .into_iter()
        .map(|(pattern, color)| {
            let pattern = pattern.and_then(|id| {
                registries.variant_registry_entry("minecraft:banner_pattern", id)
            });
            (pattern.and_then(BannerPattern::from_java_identifier), color)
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

/// The id of the pattern, if it's one of the registry, and the color of each layer
///
/// Ported from: `ItemTypes.readBannerPatternLayer`
fn banner_layers(mut value: Bytes) -> Option<Vec<(Option<i32>, i32)>> {
    let count = read_varint(&mut value).ok()?;
    (0..count)
        .map(|_| {
            let id = read_varint(&mut value).ok()? - 1;
            if id < 0 {
                read_string(&mut value).ok()?; // asset id
                read_string(&mut value).ok()?; // translation key
            }
            Some(((id >= 0).then_some(id), read_varint(&mut value).ok()?))
        })
        .collect()
}

/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/Fireworks.java
#[derive(Debug, PartialEq)]
struct Explosion {
    shape: i32,
    colors: Vec<i32>,
    fade_colors: Vec<i32>,
    trail: bool,
    twinkle: bool,
}

impl Explosion {
    /// Ported from: `ItemTypes.readFireworkExplosion`
    fn read(value: &mut Bytes) -> Option<Self> {
        let shape = read_varint(value).ok()?;
        let mut colors = || -> Option<Vec<i32>> {
            let count = read_varint(value).ok()?;
            (0..count).map(|_| value.try_get_i32().ok()).collect()
        };
        Some(Self {
            shape,
            colors: colors()?,
            fade_colors: colors()?,
            trail: value.try_get_u8().ok()? != 0,
            twinkle: value.try_get_u8().ok()? != 0,
        })
    }

    /// Ported from: `FireworkRocketItem.translateExplosionToBedrock`
    fn to_bedrock(&self) -> Value {
        let colors = |colors: &[i32]| {
            Value::ByteArray(colors.iter().map(|color| FireworkColor::from_java_rgb(*color)).collect())
        };
        Value::Compound(Compound::from([
            ("FireworkType".into(), Value::Byte(self.shape as i8)),
            ("FireworkColor".into(), colors(&self.colors)),
            ("FireworkFade".into(), colors(&self.fade_colors)),
            ("FireworkTrail".into(), Value::Byte(i8::from(self.trail))),
            ("FireworkFlicker".into(), Value::Byte(i8::from(self.twinkle))),
        ]))
    }

    /// Mostly replicates Java's own rendering code, as Java determines the final firework star
    /// color client-side while Bedrock determines it server-side.
    fn color_of_star(&self) -> Option<i32> {
        let count = i32::try_from(self.colors.len()).ok().filter(|count| *count > 0)?;
        let average = |shift: i32| {
            self.colors.iter().map(|color| (color >> shift) & 255).sum::<i32>() / count
        };
        Some(average(16) << 16 | average(8) << 8 | average(0))
    }
}

/// The duration of the flight and the explosions
///
/// Ported from: `ItemTypes.readFireworks`
fn fireworks(mut value: Bytes) -> Option<(i32, Vec<Explosion>)> {
    let flight = read_varint(&mut value).ok()?;
    let count = read_varint(&mut value).ok()?;
    let explosions: Option<_> = (0..count).map(|_| Explosion::read(&mut value)).collect();
    Some((flight, explosions?))
}

/// The explosions are not visible on their own, due to this being a data driven item.
fn firework_lore(flight: i32, explosions: &[Explosion]) -> Vec<String> {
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
        let shape = format!("item.fireworksCharge.type.{}", explosion.shape);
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
        if explosion.trail {
            lore.push(with_translation(&["§r  ", "item.fireworksCharge.trail"]));
        }
        if explosion.twinkle {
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
    use geyserite_protocol_java::data::{InstrumentHolder, PotionContents};

    fn with(component: DataComponentType, value: DataComponentValue) -> DataComponents {
        let mut components = DataComponents::new();
        components.put(component, value);
        components
    }

    fn data(java_identifier: &str, components: &DataComponents) -> Option<i16> {
        data_value(&RegistryCache::new(), "en_us", java_identifier, components)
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
    fn some_maps_and_bottles_have_a_data_value() {
        let map = |color| {
            let color = with(DataComponentType::MapColor, DataComponentValue::Int(color));
            data("minecraft:filled_map", &color)
        };
        assert_eq!(map(3830373), Some(3));
        assert_eq!(map(1), None);
        let bottle = with(DataComponentType::OminousBottleAmplifier, DataComponentValue::Int(4));
        assert_eq!(data("minecraft:ominous_bottle", &bottle), Some(4));
        // An instrument that the registry doesn't have
        let holder = DataComponentValue::Instrument(InstrumentHolder::RegistryId(3));
        assert_eq!(data("minecraft:goat_horn", &with(DataComponentType::Instrument, holder)), None);
    }

    #[test]
    fn some_items_become_another_one() {
        let none = DataComponents::new();
        let level = |level: &[u8]| {
            let value = [&[1, 5][..], b"level", &[level.len() as u8], level].concat();
            let state = with(DataComponentType::BlockState, DataComponentValue::Raw(value));
            bedrock_identifier("minecraft:light", &state)
        };
        assert_eq!(level(b"7").unwrap(), "minecraft:light_block_7");
        assert_eq!(
            bedrock_identifier("minecraft:light", &none).unwrap(),
            "minecraft:light_block_15"
        );
        assert_eq!(bedrock_identifier("minecraft:compass", &none), None);
        let tracker = DataComponentValue::Raw(vec![0, 1]);
        let compass = with(DataComponentType::LodestoneTracker, tracker);
        assert_eq!(
            bedrock_identifier("minecraft:compass", &compass).unwrap(),
            "minecraft:lodestone_compass"
        );
    }

    #[test]
    fn a_lodestone_has_a_position() {
        let (x, y, z) = (-5i64, -60i64, 1000i64);
        let packed = (x & 0x3FF_FFFF) << 38 | (z & 0x3FF_FFFF) << 12 | (y & 0xFFF);
        let mut tracker = vec![1, 19];
        tracker.extend(b"minecraft:overworld");
        tracker.extend(packed.to_be_bytes());
        tracker.push(1);
        assert_eq!(
            lodestone_position(tracker.into()),
            Some((-5, -60, 1000, "minecraft:overworld".to_string()))
        );
        assert_eq!(lodestone_position(Bytes::from_static(&[0, 1])), None);
    }

    /// A rocket with a red ball that fades to blue and has a trail
    const ROCKET: &[u8] =
        &[2, 1, 1, 1, 0, 0xB3, 0x31, 0x2C, 1, 0, 0x25, 0x33, 0x92, 1, 0];

    #[test]
    fn rockets_tell_what_they_do_in_their_lore() {
        let (flight, explosions) = fireworks(Bytes::from_static(ROCKET)).unwrap();
        assert_eq!(flight, 2);
        let Value::Compound(nbt) = explosions[0].to_bedrock() else { panic!() };
        assert_eq!(nbt["FireworkColor"], Value::ByteArray(vec![1]));
        assert_eq!(nbt["FireworkFade"], Value::ByteArray(vec![4]));
        assert_eq!(nbt["FireworkTrail"], Value::Byte(1));
        assert_eq!(explosions[0].color_of_star(), Some(0xB3312C));

        let lore = firework_lore(flight, &explosions);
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
        let mut components = with(
            DataComponentType::BannerPatterns,
            DataComponentValue::Raw(vec![1, 4, 14]),
        );
        let mut tag = Compound::new();
        banner_patterns(&RegistryCache::new(), &components, &mut tag);
        assert_eq!(tag["Patterns"], Value::List(vec![]));

        assert_eq!(banner_layers(Bytes::from_static(&[1, 4, 14])), Some(vec![(Some(3), 14)]));
        components.put(DataComponentType::BannerPatterns, DataComponentValue::Raw(vec![]));
        let mut tag = Compound::new();
        banner_patterns(&RegistryCache::new(), &components, &mut tag);
        assert!(tag.is_empty());
    }
}
