//! Items the Java server sends as NBT, for example the ones a block entity shows
//!
//! Ported from: org/geysermc/geyser/item/parser/ItemStackParser.java
//!
//! Only the components that change how the item looks are read.

use geyserite_protocol_java::data::component::{
    BannerPattern, BannerPatternLayer, FireworkExplosion, Holder,
};
use geyserite_protocol_java::data::{
    CustomModelData, DataComponentType, DataComponentValue, DataComponents, Enchantment,
    ItemEnchantments, ItemStackTemplate, PotDecorations, PotionContents, ProfileProperty, ResolvableProfile,
};
use nbtx::Value;

use crate::inventory::banner::DyeColor;
use crate::inventory::{GeyserItemStack, Potion};
use crate::item::FireworkExplosionShape;
use crate::session::GeyserSession;
use crate::translator::item::item_details::translated_item_nbt;
use crate::util::entity_utils::EntityUtils;
use crate::util::nbt_map::{as_compound, Compound, NbtMapExt};
use crate::util::with_namespace;

const AIR_ID: i32 = 0;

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

fn registry_id(session: &GeyserSession, registry: &str, key: &str) -> Option<i32> {
    session.java_registries().keys(registry)?.id(key)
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
    let layers = layers.iter().map(|layer| {
        let layer = as_compound(layer)?;
        // Patterns can be an ID or inline
        let pattern = match layer.get("pattern")? {
            Value::String(id) => {
                Holder::RegistryId(registry_id(session, "minecraft:banner_pattern", id)?)
            }
            Value::Compound(inline) => Holder::Custom(BannerPattern {
                asset_id: with_namespace(inline.string("asset_id")).into_owned(),
                translation_key: inline.string("translation_key").to_string(),
            }),
            _ => return None,
        };
        let color_id = DyeColor::from_java_identifier(layer.string("color"))?.ordinal().into();
        Some(BannerPatternLayer { pattern, color_id })
    });
    Some(DataComponentValue::BannerPatterns(layers.collect::<Option<_>>()?))
}

fn enchantments(session: &GeyserSession, value: &Value) -> Option<DataComponentValue> {
    let enchantments = as_compound(value)?
        .iter()
        .map(|(key, level)| {
            let Value::Int(level) = level else { return None };
            Some(Enchantment { id: registry_id(session, "minecraft:enchantment", key)?, level: *level })
        })
        .collect::<Option<_>>()?;
    Some(DataComponentValue::Enchantments(ItemEnchantments { enchantments }))
}

fn firework_explosion(value: &Value) -> Option<DataComponentValue> {
    let raw = as_compound(value)?;
    let shape = FireworkExplosionShape::from_java_identifier(raw.string("shape"))?;
    Some(DataComponentValue::FireworkExplosion(Box::new(FireworkExplosion {
        shape_id: shape as i32,
        colors: ints(raw.list("colors")),
        fade_colors: ints(raw.list("fade_colors")),
        has_trail: raw.byte("has_trail") != 0,
        has_twinkle: raw.byte("has_twinkle") != 0,
    })))
}

fn custom_model_data(value: &Value) -> Option<DataComponentValue> {
    let raw = as_compound(value)?;
    let floats = raw.list("floats").iter();
    let flags = raw.list("flags").iter();
    let strings = raw.list("strings").iter();
    Some(DataComponentValue::CustomModelData(Box::new(CustomModelData {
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
    })))
}

fn pot_decorations(session: &GeyserSession, value: &Value) -> Option<DataComponentValue> {
    let faces = as_compound(value)?;
    let face = |name| faces.compound(name).map(|item| parse_item_stack(session, item));
    Some(DataComponentValue::PotDecorations(Box::new(PotDecorations {
        back: face("back"),
        left: face("left"),
        right: face("right"),
        front: face("front"),
    })))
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
    // Nobody asks Mojang for the skin of a profile with a name and an id. The Java Geyser also wants to do so if
    // there are no properties, but its profiles never tell that these are missing.
    let dynamic = uuid.is_none() || name.as_deref().is_none_or(str::is_empty);
    ResolvableProfile { name, uuid, properties, dynamic, ..Default::default() }
}

/// `None` if it can't be parsed, the item is shown without it then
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
        DataComponentType::DyedColor => int(raw),
        DataComponentType::EnchantmentGlintOverride => match raw {
            Value::Byte(value) => Some(DataComponentValue::Bool(*value != 0)),
            _ => None,
        },
        DataComponentType::Enchantments | DataComponentType::StoredEnchantments => {
            enchantments(session, raw)
        }
        DataComponentType::FireworkExplosion => firework_explosion(raw),
        DataComponentType::ItemModel => match raw {
            Value::String(model) => Some(DataComponentValue::String(with_namespace(model).into_owned())),
            _ => None,
        },
        DataComponentType::PotDecorations => pot_decorations(session, raw),
        DataComponentType::PotionContents => {
            let raw = as_compound(raw)?;
            let potion = Potion::from_java_identifier(&with_namespace(raw.string("potion")));
            Some(DataComponentValue::PotionContents(Box::new(PotionContents {
                custom_name: raw.string_or_none("custom_name").map(str::to_string),
                custom_color: raw.long_or_none("custom_color").map_or(-1, |color| color as i32),
                ..potion.map_or(PotionContents::new(-1), Potion::to_component)
            })))
        }
        DataComponentType::Profile => {
            Some(DataComponentValue::Profile(Box::new(parse_resolvable_profile(as_compound(raw)?))))
        }
        // The others don't change how the item looks
        _ => None,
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
        } else {
            tracing::debug!("Failed to parse component {key} from {raw:?}");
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::java::JavaRegistries;

    fn text(text: &str) -> Value {
        Value::String(text.to_string())
    }

    fn compound(entries: &[(&str, Value)]) -> Compound {
        entries.iter().map(|(key, value)| (key.to_string(), value.clone())).collect()
    }

    #[test]
    fn a_profile_with_a_name_and_an_id_is_complete() {
        let (name, id) = (("name", text("Notch")), ("id", Value::IntArray(vec![1, 2, 3, 4])));
        let is_dynamic = |entries: &[(&str, Value)]| parse_resolvable_profile(&compound(entries)).dynamic;
        // Paper leaves an empty list of properties out
        assert!(!is_dynamic(&[name.clone(), id.clone()]));
        assert!(is_dynamic(&[name]));
        assert!(is_dynamic(&[("name", text("")), id.clone()]));
        assert!(is_dynamic(&[id]));
    }

    #[tokio::test]
    async fn components_with_unknown_entries_are_left_out() {
        let session = GeyserSession::for_test().await;
        session
            .java_registry_cache()
            .set_for_test(&[(JavaRegistries::ENCHANTMENT.name, &[("minecraft:mending", None), ("minecraft:sharpness", None)])]);
        let parse = |component: &str, value: Value| {
            let patch = parse_data_component_patch(&session, &compound(&[(component, value)]));
            patch.get(DataComponentType::from_key(component).unwrap()).cloned()
        };
        let enchantments = |entries: &[(&str, Value)]| Value::Compound(compound(entries));

        let sharpness = [Enchantment { id: 1, level: 3 }].to_vec();
        assert_eq!(
            parse("minecraft:enchantments", enchantments(&[("sharpness", Value::Int(3))])),
            Some(DataComponentValue::Enchantments(ItemEnchantments { enchantments: sharpness }))
        );
        let unknown = enchantments(&[("sharpness", Value::Int(3)), ("other:unknown", Value::Int(1))]);
        assert_eq!(parse("minecraft:enchantments", unknown), None);
        let layer = compound(&[("pattern", text("other:unknown")), ("color", text("red"))]);
        assert_eq!(parse("minecraft:banner_patterns", Value::List(vec![Value::Compound(layer)])), None);

        let brew = compound(&[("potion", text("healing")), ("custom_name", text("brew"))]);
        let expected =
            PotionContents { custom_name: Some("brew".to_string()), ..Potion::Healing.to_component() };
        assert_eq!(
            parse("minecraft:potion_contents", Value::Compound(brew)),
            Some(DataComponentValue::PotionContents(Box::new(expected)))
        );
    }
}
