//! What the client has to know about armor trims for its smithing table
//!
//! Ported from: org/geysermc/geyser/inventory/recipe/TrimRecipes.java

use bedrock_protocol_rs::packet as bedrock;
use bedrock_protocol_rs::packet::TrimDataPacket;
use geyserite_protocol_java::data::component::{TrimMaterial, TrimMaterialHolder, TrimPattern};
use geyserite_protocol_java::data::{component_from_json, DataComponentType, DataComponentValue};
use serde_json::Value as Json;

use crate::inventory::{GeyserItemStack, GeyserSmithingRecipe};
use crate::registry::java::reader::Context;
use crate::registry::java::JavaRegistries;
use crate::session::GeyserSession;
use crate::translator::text::{convert_message, RESET};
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

/// The legacy codes for the style of a description, which can also be bold and so on. The client uses
/// them when the mouse is over the item.
fn legacy_style(description: &str) -> String {
    const STYLE: [&str; 6] = ["color", "bold", "italic", "obfuscated", "strikethrough", "underlined"];
    let mut description: Json = component_from_json(description).unwrap_or_default();
    // A list is its first component, with the others behind it
    while let Json::Array(parts) = description {
        description = parts.into_iter().next().unwrap_or_default();
    }
    let mut space = serde_json::Map::from_iter([("text".to_string(), " ".into())]);
    if let Json::Object(description) = description {
        space.extend(description.into_iter().filter(|(name, _)| STYLE.contains(&name.as_str())));
    }
    let legacy = convert_message(&Json::Object(space).to_string(), "en_us");
    legacy.strip_prefix(RESET).unwrap_or(&legacy).trim().to_string()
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
        let color = legacy_style(&material.description);
        bedrock::TrimMaterial::new(minimal_key(key), color, item.to_string())
    });
    let patterns = registries.registry(JavaRegistries::TRIM_PATTERN).entries();
    let patterns = patterns.map(|(_, key, _)| {
        // Java has a description for this, but the client wants the template
        let template = format!("{key}{TEMPLATE_SUFFIX}");
        let item = items.get_by_identifier(&template).map_or(AIR, |item| item.bedrock_identifier);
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
    let mappings = session.item_mappings();
    mappings
        .iter()
        .filter_map(|mapping| {
            let material = GeyserItemStack::new(mapping.java_id, 1).get_component(
                mapping.java_identifier,
                &components,
                DataComponentType::ProvidesTrimMaterial,
            )?;
            match material {
                DataComponentValue::ProvidesTrimMaterial(holder) => {
                    Some((*holder, mapping.bedrock_identifier.to_string()))
                }
                _ => None,
            }
        })
        .collect()
}

/// Learns a recipe from the items in a smithing table and what Java makes from them. `None` if the
/// client already recognizes it. Also gives its network id.
///
/// Ported from: `TrimRecipes.addDiscoveredRecipe`
pub fn add_discovered_recipe(
    session: &GeyserSession,
    template: &GeyserItemStack,
    input: &GeyserItemStack,
    material: &GeyserItemStack,
    output: &GeyserItemStack,
) -> Option<(i32, GeyserSmithingRecipe)> {
    let is_trim = session
        .item_mappings()
        .get_mapping(template.java_id())
        .is_some_and(|mapping| mapping.java_identifier.ends_with(TEMPLATE_SUFFIX));
    let registries = session.java_registries();
    let known = session
        .recipe_cache()
        .smithing_recipes()
        .any(|recipe| recipe.is_trim() == is_trim && recipe.matches(&registries, template, input, material));
    if known {
        return None;
    }

    let recipe = GeyserSmithingRecipe {
        template: template.as_ingredient(),
        base: input.as_ingredient(),
        addition: material.as_ingredient(),
        output: (!is_trim).then(|| output.as_result_display()),
    };
    session.recipe_cache().learn_smithing(recipe.clone());
    Some((session.next_recipe_net_id(), recipe))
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
        let stack = |name| GeyserItemStack::new(session.item_mappings().get_by_identifier(name).unwrap().java_id, 1);
        let template = stack("minecraft:netherite_upgrade_smithing_template");
        let (input, output) = (stack("minecraft:diamond_sword"), stack("minecraft:netherite_sword"));
        let material = stack("minecraft:netherite_ingot");
        let discover = |template| add_discovered_recipe(&session, template, &input, &material, &output);

        let (net_id, recipe) = discover(&template).expect("the first one is new");
        assert_eq!(net_id, LAST_RECIPE_NET_ID + 1);
        assert_eq!(session.last_recipe_net_id(), LAST_RECIPE_NET_ID + 2);
        assert!(!recipe.is_trim());
        assert!(discover(&template).is_none(), "the client recognizes it now");

        // Trims have no result, and are something else than a recipe with the same items
        let (trim_id, trim) = discover(&stack("minecraft:coast_armor_trim_smithing_template")).unwrap();
        assert!(trim.is_trim());
        let data = trim.as_recipe_data(&session, 7, trim_id, &mut Default::default());
        assert_eq!(data[0].recipe_type, bedrock::CraftingDataType::SmithingTrim);
        assert!(data[0].outputs.is_empty());
        assert_eq!(data[0].inputs.len(), 3);
        assert_eq!(trim_id, net_id + 1);
    }

    #[tokio::test]
    async fn the_client_gets_the_items_of_all_trims() {
        crate::registry::Registries::load();
        let session = GeyserSession::for_test().await;
        let vanilla = [
            "resin",
            "redstone",
            "quartz",
            "netherite",
            "lapis",
            "iron",
            "gold",
            "emerald",
            "diamond",
            "copper",
            "amethyst",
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
        assert_eq!(materials[1..3], [("redstone", "§m", "minecraft:redstone"), ("quartz", "§h", "minecraft:quartz")]);
        assert_eq!(materials[11..], [("other:frost", "", AIR)]);
        let patterns: Vec<_> = data.patterns.iter().map(|it| (it.item_name.as_str(), it.pattern_id.as_str())).collect();
        assert_eq!(patterns, [("minecraft:coast_armor_trim_smithing_template", "coast"), (AIR, "other:lines")]);
    }

    /// What `TrimRecipes.translateJavaTrimMaterial` makes of them. Vanilla only has colors.
    #[test]
    fn a_trim_has_the_whole_style_of_its_description() {
        for (description, expected) in [
            (r#"{"text":"A","color":"light_purple"}"#, "§d"),
            (r#"{"text":"A","color":"light_purple","bold":true}"#, "§d§l"),
            (r#"{"text":"A","bold":true}"#, "§l"),
            (r##"{"translate":"a","color":"#971607","with":["b"],"extra":["c"]}"##, "§m"),
            (r#"[{"text":"A","color":"red"},{"text":"B","color":"blue"}]"#, "§c"),
            (r#"{"text":"A","underlined":true}"#, ""),
            (r#""A""#, ""),
        ] {
            assert_eq!(legacy_style(description), expected, "{description}");
        }
    }
}
