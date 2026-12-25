//! What the client has to know about armor trims for its smithing table
//!
//! Ported from: org/geysermc/geyser/inventory/recipe/TrimRecipes.java

use bedrock_protocol_rs::packet::{TrimDataPacket, TrimMaterial, TrimPattern};
use geyserite_protocol_java::data::{DataComponentType, DataComponentValue, ResourceKey, TrimMaterialHolder};
use nbtx::Value;

use crate::inventory::GeyserItemStack;
use crate::session::cache;
use crate::session::cache::registry::{JavaRegistries, RegistryEntryContext};
use crate::session::GeyserSession;
use crate::text::chat_color;
use crate::translator::text::color_to_code;
use crate::util::nbt_map::{Compound, NbtMapExt};

const AIR: &str = "minecraft:air";

/// Ported from: `TrimRecipes.readTrimMaterial`
pub fn read_trim_material(context: &RegistryEntryContext) -> cache::TrimMaterial {
    let no_data = Compound::new();
    let data = match context.data() {
        Value::Compound(data) => data,
        _ => &no_data,
    };
    // The client shows it when hovering over the item
    let color = data
        .compound("description")
        .and_then(|description| color_to_code(description.string("color")))
        .map_or_else(|| chat_color::WHITE.to_string(), |code| format!("{}{code}", chat_color::ESCAPE));
    cache::TrimMaterial { palette_id: ResourceKey::parse(data.string("palette_id")).to_string(), color, ..Default::default() }
}

/// All trims of the server
///
/// Ported from: `TrimRecipes.initializeBedrockTrimRecipes`
pub fn trim_data(session: &GeyserSession) -> TrimDataPacket {
    let providers = material_providers(session);
    let registries = session.registry_cache().read();
    let items = session.item_mappings();

    let ids = |registry: &str| 0..registries.registry_size(registry) as i32;
    let materials = ids(JavaRegistries::TRIM_MATERIAL)
        .filter_map(|id| registries.trim_material_by_id(id))
        .map(|material| {
            let provides = |holder: &TrimMaterialHolder| match holder {
                TrimMaterialHolder::RegistryId(id) => *id == material.registry_id,
                TrimMaterialHolder::Custom(custom) => {
                    ResourceKey::parse(&custom.palette_id).to_string() == material.palette_id
                },
            };
            // The last item wins, as in the map Java has
            let item = providers.iter().rev().find(|(holder, _)| provides(holder));
            // Custom materials may have no item
            let item = item.map_or(AIR, |(_, identifier)| identifier.as_str());
            TrimMaterial::new(minimal_key(&material.id), material.color.clone(), item.to_string())
        })
        .collect();
    let patterns = ids(JavaRegistries::TRIM_PATTERN)
        .filter_map(|id| registries.trim_pattern_by_id(id))
        .map(|pattern| {
            // Java has a description for this, but the client wants the template
            let template = format!("{}_armor_trim_smithing_template", pattern.id);
            let item = items.get_by_identifier(&template).map_or(AIR, |item| item.bedrock_identifier.as_str());
            TrimPattern::new(item.to_string(), minimal_key(&pattern.id))
        })
        .collect();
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
    use super::*;
    use crate::translator::protocol::java::registry_data::{
        ClientboundRegistryDataPacket, JavaRegistryDataTranslator, RegistryEntry,
    };
    use crate::translator::PacketTranslator;

    #[tokio::test]
    async fn the_client_gets_the_items_of_all_trims() {
        crate::registry::Registries::load();
        let session = GeyserSession::for_test().await;
        let load = |registry: &str, entries: &[(&str, Option<Value>)]| {
            let entry = |(id, data): &(&str, Option<Value>)| RegistryEntry { id: id.to_string(), data: data.clone() };
            let entries = entries.iter().map(entry).collect();
            let packet = ClientboundRegistryDataPacket { registry_id: registry.to_string(), entries };
            JavaRegistryDataTranslator.translate(&session, packet);
        };
        let vanilla = [
            "resin", "redstone", "quartz", "netherite", "lapis", "iron", "gold", "emerald",
            "diamond", "copper", "amethyst",
        ]
        .map(|name| format!("minecraft:{name}"));
        let mut materials: Vec<_> = vanilla.iter().map(|id| (id.as_str(), None)).collect();
        materials.push(("other:frost", Some(Value::Compound(Compound::new()))));
        load(JavaRegistries::TRIM_MATERIAL, &materials);
        load(JavaRegistries::TRIM_PATTERN, &[("minecraft:coast", None), ("other:lines", None)]);
        session.component_cache().write().resolve_components(&session.registry_cache().read());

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
