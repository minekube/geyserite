//! Items the Java server sends as NBT, for example the ones a block entity shows
//!
//! Ported from: org/geysermc/geyser/item/parser/ItemStackParser.java
//!
//! Only the components that change how the item looks are read.

use bytes::{BufMut, BytesMut};
use geyserite_protocol_java::data::{
    CustomModelData, DataComponentType, DataComponentValue, DataComponents, Enchantment,
    ItemEnchantments, ItemStackTemplate, PotionContents, ProfileProperty, ResolvableProfile,
};
use geyserite_protocol_java::packet::{write_string, write_varint};
use nbtx::Value;

use crate::inventory::banner::DyeColor;
use crate::inventory::{GeyserItemStack, Potion};
use crate::item::FireworkExplosionShape;
use crate::session::GeyserSession;
use crate::translator::item::item_details::translated_item_nbt;
use crate::util::entity_utils::EntityUtils;
use crate::util::nbt_map::{as_compound, Compound, NbtMapExt};

const AIR_ID: i32 = 0;

fn with_namespace(key: &str) -> String {
    if key.contains(':') { key.to_string() } else { format!("minecraft:{key}") }
}

fn item_id(session: &GeyserSession, identifier: &str) -> i32 {
    if identifier.is_empty() {
        return AIR_ID;
    }
    match session.item_mappings().get_by_identifier(&with_namespace(identifier)) {
        Some(mapping) => mapping.java_id,
        None => {
            tracing::warn!("Received unknown item ID {identifier} whilst parsing NBT item stack!");
            AIR_ID
        }
    }
}

fn registry_id(session: &GeyserSession, registry: &str, key: &str) -> i32 {
    session.registry_cache().read().resolvable_network_id(registry, &with_namespace(key))
}

fn dye_color(value: &Value) -> Option<DataComponentValue> {
    let Value::String(color) = value else { return None };
    Some(DataComponentValue::Int(DyeColor::from_java_identifier(color)?.ordinal().into()))
}

fn int(value: &Value) -> Option<DataComponentValue> {
    match value {
        Value::Int(value) => Some(DataComponentValue::Int(*value)),
        _ => None,
    }
}

fn ints(values: &[Value]) -> Vec<i32> {
    values.iter().filter_map(|it| if let Value::Int(it) = it { Some(*it) } else { None }).collect()
}

fn banner_patterns(session: &GeyserSession, value: &Value) -> Option<DataComponentValue> {
    let Value::List(layers) = value else { return None };
    let mut bytes = BytesMut::new();
    write_varint(&mut bytes, layers.len() as i32);
    for layer in layers {
        let layer = as_compound(layer)?;
        // Patterns can be an ID or inline
        match layer.get("pattern")? {
            Value::String(id) => {
                write_varint(&mut bytes, registry_id(session, "minecraft:banner_pattern", id) + 1);
            }
            Value::Compound(inline) => {
                write_varint(&mut bytes, 0);
                write_string(&mut bytes, &with_namespace(inline.string("asset_id")));
                write_string(&mut bytes, inline.string("translation_key"));
            }
            _ => return None,
        }
        let color = DyeColor::from_java_identifier(layer.string("color"))?;
        write_varint(&mut bytes, color.ordinal().into());
    }
    Some(DataComponentValue::Raw(bytes.to_vec()))
}

fn enchantments(session: &GeyserSession, value: &Value) -> Option<DataComponentValue> {
    let enchantments = as_compound(value)?
        .iter()
        .map(|(key, level)| {
            let Value::Int(level) = level else { return None };
            Some(Enchantment { id: registry_id(session, "minecraft:enchantment", key), level: *level })
        })
        .collect::<Option<_>>()?;
    Some(DataComponentValue::Enchantments(ItemEnchantments { enchantments, show_in_tooltip: true }))
}

fn firework_explosion(value: &Value) -> Option<DataComponentValue> {
    let raw = as_compound(value)?;
    let shape = FireworkExplosionShape::from_java_identifier(raw.string("shape"))?;
    let mut bytes = BytesMut::new();
    write_varint(&mut bytes, shape as i32);
    for key in ["colors", "fade_colors"] {
        let colors = ints(raw.list(key));
        write_varint(&mut bytes, colors.len() as i32);
        colors.into_iter().for_each(|color| bytes.put_i32(color));
    }
    bytes.put_u8((raw.byte("has_trail") != 0).into());
    bytes.put_u8((raw.byte("has_twinkle") != 0).into());
    Some(DataComponentValue::Raw(bytes.to_vec()))
}

fn custom_model_data(value: &Value) -> Option<DataComponentValue> {
    let raw = as_compound(value)?;
    let floats = raw.list("floats").iter();
    let flags = raw.list("flags").iter();
    let strings = raw.list("strings").iter();
    Some(DataComponentValue::CustomModelData(CustomModelData {
        floats: floats
            .filter_map(|it| if let Value::Float(it) = it { Some(*it) } else { None })
            .collect(),
        bools: flags
            .filter_map(|it| if let Value::Byte(it) = it { Some(*it != 0) } else { None })
            .collect(),
        strings: strings
            .filter_map(|it| if let Value::String(it) = it { Some(it.clone()) } else { None })
            .collect(),
        colors: ints(raw.list("colors")),
    }))
}

fn pot_decorations(session: &GeyserSession, value: &Value) -> Option<DataComponentValue> {
    let Value::List(items) = value else { return None };
    let mut bytes = BytesMut::new();
    write_varint(&mut bytes, items.len() as i32);
    for item in items {
        let Value::String(item) = item else { return None };
        write_varint(&mut bytes, item_id(session, item));
    }
    Some(DataComponentValue::Raw(bytes.to_vec()))
}

/// Ported from: `SkullBlockEntityTranslator.parseResolvableProfile`
pub fn parse_resolvable_profile(profile: &Compound) -> ResolvableProfile {
    let uuid = match profile.get("id") {
        Some(Value::IntArray(id)) => EntityUtils::uuid_from_int_array(id),
        _ => None,
    };
    let name = profile.string_or_none("name").map(str::to_string);
    let properties: Vec<_> = profile
        .compounds("properties")
        .map(|property| ProfileProperty {
            name: property.string("name").to_string(),
            value: property.string("value").to_string(),
            signature: property.string_or_none("signature").map(str::to_string),
        })
        .collect();
    // Only if all fields are present, then the profile is a static one
    let dynamic = uuid.is_none() || name.is_none() || !profile.contains_key("properties");
    ResolvableProfile { name, uuid, properties, dynamic, skin: Default::default() }
}

fn parse_data_component(
    session: &GeyserSession,
    component: DataComponentType,
    raw: &Value,
) -> Option<DataComponentValue> {
    match component {
        DataComponentType::BannerPatterns => banner_patterns(session, raw),
        DataComponentType::BaseColor | DataComponentType::Dye => dye_color(raw),
        DataComponentType::ChargedProjectiles => {
            let Value::List(projectiles) = raw else { return None };
            let projectiles = projectiles.iter().filter_map(as_compound);
            Some(DataComponentValue::ItemStackList(
                projectiles.map(|it| parse_item_stack(session, it)).collect(),
            ))
        }
        DataComponentType::CustomModelData => custom_model_data(raw),
        DataComponentType::DyedColor | DataComponentType::MapColor => int(raw),
        DataComponentType::EnchantmentGlintOverride => match raw {
            Value::Byte(value) => Some(DataComponentValue::Bool(*value != 0)),
            _ => None,
        },
        DataComponentType::Enchantments | DataComponentType::StoredEnchantments => {
            enchantments(session, raw)
        }
        DataComponentType::FireworkExplosion => firework_explosion(raw),
        DataComponentType::ItemModel => match raw {
            Value::String(model) => Some(DataComponentValue::String(with_namespace(model))),
            _ => None,
        },
        DataComponentType::PotDecorations => pot_decorations(session, raw),
        DataComponentType::PotionContents => {
            let raw = as_compound(raw)?;
            let potion = Potion::from_java_identifier(&with_namespace(raw.string("potion")));
            Some(DataComponentValue::PotionContents(PotionContents {
                potion_id: potion.map_or(-1, |potion| potion.to_component().potion_id()),
                custom_color: raw.long_or_none("custom_color").map_or(-1, |color| color as i32),
            }))
        }
        DataComponentType::Profile => {
            Some(DataComponentValue::Profile(parse_resolvable_profile(as_compound(raw)?)))
        }
        _ => {
            tracing::debug!("Ignoring data component {component:?} whilst parsing NBT patch");
            None
        }
    }
}

pub fn parse_data_component_patch(session: &GeyserSession, map: &Compound) -> DataComponents {
    let mut patch = DataComponents::new();
    for (key, raw) in map {
        // When a component starts with a '!', indicates removal of the component from the default
        // component set
        let (key, removal) = key.strip_prefix('!').map_or((key.as_str(), false), |key| (key, true));
        let Some(component) = DataComponentType::from_key(key) else {
            tracing::warn!("Received unknown data component {key} in NBT data component patch");
            continue;
        };
        if removal {
            patch.mark_removed(component);
        } else if let Some(value) = parse_data_component(session, component, raw) {
            patch.put(component, value);
        }
    }
    patch
}

pub fn parse_item_stack(session: &GeyserSession, map: &Compound) -> ItemStackTemplate {
    let components = map.compound("components");
    ItemStackTemplate {
        item_id: item_id(session, map.string("id")),
        count: map.int("count"),
        data_components: components
            .map(|components| parse_data_component_patch(session, components))
            .unwrap_or_default(),
    }
}

/// The item as Bedrock has it in block entities
pub fn java_item_stack_to_bedrock(session: &GeyserSession, map: &Compound) -> Compound {
    let item = parse_item_stack(session, map);
    let item =
        GeyserItemStack::with_data_components(item.item_id, item.count, item.data_components);
    translated_item_nbt(session, &item)
}
