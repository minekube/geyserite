//! What the client has to know about armor trims for its smithing table
//!
//! Ported from: org/geysermc/geyser/inventory/recipe/TrimRecipes.java

use bedrock_protocol_rs::packet as bedrock;
use bedrock_protocol_rs::packet::TrimDataPacket;
use geyserite_protocol_java::data::component::{TrimMaterial, TrimMaterialHolder, TrimPattern};
use geyserite_protocol_java::data::{DataComponentType, DataComponentValue};
use serde_json::Value as Json;

use crate::inventory::GeyserItemStack;
use crate::registry::java::reader::Context;
use crate::registry::java::JavaRegistries;
use crate::session::GeyserSession;
use crate::text::chat_color;
use crate::translator::text::color_to_code;
use crate::util::nbt_map::NbtMapExt;
use crate::util::with_namespace;

const AIR: &str = "minecraft:air";

/// Ported from: `TrimRecipes.readTrimMaterial`
pub fn read_trim_material(context: &Context) -> Result<TrimMaterial, String> {
    let palette_id = with_namespace(context.data_as_map()?.string("palette_id")).into_owned();
    Ok(TrimMaterial { palette_id, description: context.parse_description()? })
}

/// Ported from: `TrimRecipes.readTrimPattern`
pub fn read_trim_pattern(context: &Context) -> Result<TrimPattern, String> {
    let data = context.data_as_map()?;
    Ok(TrimPattern {
        asset_id: with_namespace(data.string("asset_id")).into_owned(),
        description: context.parse_description()?,
        decal: data.bool_or("decal", false),
    })
}

/// The legacy color of a description. The client uses it when the mouse is over the item.
fn legacy_color(description: &str) -> String {
    let description: Json = serde_json::from_str(description).unwrap_or_default();
    match description["color"].as_str().and_then(color_to_code) {
        Some(code) => format!("{}{code}", chat_color::ESCAPE),
        None => chat_color::WHITE.to_string(),
    }
}

/// All trims of the server
///
/// Ported from: `TrimRecipes.initializeBedrockTrimRecipes`
pub fn trim_data(session: &GeyserSession) -> TrimDataPacket {
    let providers = material_providers(session);
    let registries = session.java_registries();
    let items = session.item_mappings();

    let materials = registries.registry(JavaRegistries::TRIM_MATERIAL).entries();
    let materials = materials.map(|(id, key, material)| {
        let provides = |holder: &TrimMaterialHolder| match holder {
            TrimMaterialHolder::RegistryId(provided) => *provided == id,
            TrimMaterialHolder::Custom(custom) => {
                with_namespace(&custom.palette_id) == with_namespace(&material.palette_id)
            }
        };
        // The last item wins, as in the map Java has
        let item = providers.iter().rev().find(|(holder, _)| provides(holder));
        // Custom materials may have no item
        let item = item.map_or(AIR, |(_, identifier)| identifier.as_str());
        let color = legacy_color(&material.description);
        bedrock::TrimMaterial::new(minimal_key(key), color, item.to_string())
    });
    let patterns = registries.registry(JavaRegistries::TRIM_PATTERN).entries();
    let patterns = patterns.map(|(_, key, _)| {
        // Java has a description for this, but the client wants the template
        let template = format!("{key}_armor_trim_smithing_template");
        let item = items.get_by_identifier(&template).map_or(AIR, |item| item.bedrock_identifier.as_str());
        bedrock::TrimPattern::new(item.to_string(), minimal_key(key))
    });
    let (materials, patterns) = (materials.collect(), patterns.collect());
    TrimDataPacket { patterns, materials }
}

/// The materials that items have by default, with the Bedrock identifiers of these items
///
/// Ported from: `TrimRecipes.getTrimMaterialProviders`
fn material_providers(session: &GeyserSession) -> Vec<(TrimMaterialHolder, String)> {
    let components = session.component_cache().read();
    let mut mappings: Vec<_> = session.item_mappings().iter().collect();
    mappings.sort_unstable_by_key(|mapping| mapping.java_id);
    mappings
        .into_iter()
        .filter_map(|mapping| {
            let material = GeyserItemStack::new(mapping.java_id, 1).get_component(
                &mapping.java_identifier,
                &components,
                DataComponentType::ProvidesTrimMaterial,
            )?;
            match material {
                DataComponentValue::ProvidesTrimMaterial(holder) => {
                    Some((holder, mapping.bedrock_identifier.clone()))
                }
                _ => None,
            }
        })
        .collect()
}

/// Ported from: `Key.asMinimalString`
fn minimal_key(key: &str) -> String {
    key.strip_prefix("minecraft:").unwrap_or(key).to_string()
}

#[cfg(test)]
mod tests {
    use nbtx::Value;

    use super::*;

    #[tokio::test]
    async fn the_client_gets_the_items_of_all_trims() {
        crate::registry::Registries::load();
        let session = GeyserSession::for_test().await;
        let vanilla = [
            "resin", "redstone", "quartz", "netherite", "lapis", "iron", "gold", "emerald",
            "diamond", "copper", "amethyst",
        ]
        .map(|name| format!("minecraft:{name}"));
        let mut materials: Vec<_> = vanilla.iter().map(|id| (id.as_str(), None)).collect();
        let frost = Value::Compound(Default::default());
        materials.push(("other:frost", Some(frost.clone())));
        session.java_registry_cache().set_for_test(&[
            (JavaRegistries::TRIM_MATERIAL.name, &materials),
            (JavaRegistries::TRIM_PATTERN.name, &[("minecraft:coast", None), ("other:lines", Some(frost))]),
        ]);
        session.component_cache().write().resolve_components(&session.java_registries());

        let data = trim_data(&session);
        let materials: Vec<_> = data
            .materials
            .iter()
            .map(|it| (it.material_id.as_str(), it.color.as_str(), it.item_name.as_str()))
            .collect();
        assert_eq!(
            materials[1..3],
            [("redstone", "§m", "minecraft:redstone"), ("quartz", "§h", "minecraft:quartz")]
        );
        assert_eq!(materials[11..], [("other:frost", "§f", AIR)]);
        let patterns: Vec<_> =
            data.patterns.iter().map(|it| (it.item_name.as_str(), it.pattern_id.as_str())).collect();
        assert_eq!(
            patterns,
            [("minecraft:coast_armor_trim_smithing_template", "coast"), (AIR, "other:lines")]
        );
    }
}
