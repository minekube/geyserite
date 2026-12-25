//! What the client has to know about armor trims for its smithing table
//!
//! Ported from: org/geysermc/geyser/inventory/recipe/TrimRecipes.java

use bedrock_protocol_rs::packet as bedrock;
use bedrock_protocol_rs::packet::TrimDataPacket;
use geyserite_protocol_java::data::component::{TrimMaterial, TrimMaterialHolder, TrimPattern};
use geyserite_protocol_java::data::{DataComponentType, DataComponentValue};
use serde_json::Value as Json;

use crate::inventory::{GeyserItemStack, GeyserSmithingRecipe, SlotDisplay};
use crate::registry::java::reader::Context;
use crate::registry::java::JavaRegistries;
use crate::session::GeyserSession;
use crate::text::chat_color;
use crate::translator::text::color_to_code;
use crate::util::nbt_map::NbtMapExt;
use crate::util::with_namespace;

const AIR: &str = "minecraft:air";
const TEMPLATE_SUFFIX: &str = "_armor_trim_smithing_template";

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
        let template = format!("{key}{TEMPLATE_SUFFIX}");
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
                    Some((*holder, mapping.bedrock_identifier.clone()))
                }
                _ => None,
            }
        })
        .collect()
}

/// Remembers a smithing recipe of the recipe book.
///
/// Ported from: `TrimRecipes.addSmithingRecipe`
pub fn add_smithing_recipe(
    session: &GeyserSession,
    id: i32,
    net_id: i32,
    [template, base, addition]: [SlotDisplay; 3],
    result: SlotDisplay,
) -> GeyserSmithingRecipe {
    let is_trim = matches!(result, SlotDisplay::SmithingTrim { .. });
    let output = (!is_trim).then_some(result);
    let recipe = GeyserSmithingRecipe { id, net_id, template, base, addition, output };
    session.recipe_cache().add_smithing_recipe(recipe.clone());
    recipe
}

/// Learns a recipe from the items in a smithing table and what Java makes from them. `None` if the
/// client already recognizes it.
///
/// Ported from: `TrimRecipes.addDiscoveredRecipe`
pub fn add_discovered_recipe(
    session: &GeyserSession,
    template: &GeyserItemStack,
    input: &GeyserItemStack,
    material: &GeyserItemStack,
    output: &GeyserItemStack,
) -> Option<GeyserSmithingRecipe> {
    let is_trim = session
        .item_mappings()
        .get_mapping(template.java_id())
        .is_some_and(|mapping| mapping.java_identifier.ends_with(TEMPLATE_SUFFIX));
    let registries = session.java_registries();
    let known = session.recipe_cache().smithing_recipes().into_iter().any(|recipe| {
        recipe.is_trim() == is_trim && recipe.matches(&registries, template, input, material)
    });
    if known {
        return None;
    }

    let recipe = GeyserSmithingRecipe {
        id: rand::random(),
        net_id: session.next_recipe_net_id(),
        template: template.as_ingredient(),
        base: input.as_ingredient(),
        addition: material.as_ingredient(),
        output: (!is_trim).then(|| output.as_result_display()),
    };
    session.recipe_cache().add_smithing_recipe(recipe.clone());
    Some(recipe)
}

/// Ported from: `Key.asMinimalString`
fn minimal_key(key: &str) -> String {
    key.strip_prefix("minecraft:").unwrap_or(key).to_string()
}

#[cfg(test)]
mod tests {
    use nbtx::Value;

    use super::*;
    use crate::util::inventory_utils::LAST_RECIPE_NET_ID;

    /// Ported from: org/geysermc/geyser/inventory/recipe/RecipeNetIdTest.java
    #[tokio::test]
    async fn a_discovered_recipe_does_not_take_a_used_net_id() {
        crate::registry::Registries::load();
        let session = GeyserSession::for_test().await;
        let stack = |name| {
            GeyserItemStack::new(session.item_mappings().get_by_identifier(name).unwrap().java_id, 1)
        };
        let template = stack("minecraft:netherite_upgrade_smithing_template");
        let (input, output) = (stack("minecraft:diamond_sword"), stack("minecraft:netherite_sword"));
        let material = stack("minecraft:netherite_ingot");
        let discover = |template| add_discovered_recipe(&session, template, &input, &material, &output);

        let recipe = discover(&template).expect("the first one is new");
        assert_eq!(recipe.net_id, LAST_RECIPE_NET_ID + 1);
        assert_eq!(session.last_recipe_net_id(), LAST_RECIPE_NET_ID + 2);
        assert!(!recipe.is_trim());
        assert!(discover(&template).is_none(), "the client recognizes it now");

        // Trims have no result, and are something else than a recipe with the same items
        let trim = discover(&stack("minecraft:coast_armor_trim_smithing_template")).unwrap();
        assert!(trim.is_trim());
        let data = trim.as_recipe_data(&session);
        assert_eq!(data[0].recipe_type, bedrock::CraftingDataType::SmithingTrim);
        assert!(data[0].outputs.is_empty());
        assert_eq!(data[0].inputs.len(), 3);
        assert_eq!(trim.net_id, recipe.net_id + 1);
    }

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
