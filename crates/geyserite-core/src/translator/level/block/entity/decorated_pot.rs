//! The patterns on the sides of a decorated pot
//!
//! Ported from: org/geysermc/geyser/registry/loader/PotPatternRegistryLoader.java
//! Ported from: org/geysermc/geyser/translator/level/block/entity/DecoratedPotBlockEntityTranslator.java

use std::collections::HashMap;
use std::sync::LazyLock;

use geyserite_protocol_java::data::component::{ItemStackTemplate, PotDecorations};
use geyserite_protocol_java::data::{DataComponentType, DataComponentValue};
use nbtx::Value;

use super::BlockEntityTranslator;
use crate::inventory::GeyserItemStack;
use crate::level::block::BlockState;
use crate::registry::java::reader::Context;
use crate::registry::java::{JavaRegistries, JavaRegistryProvider};
use crate::session::cache::ComponentCache;
use crate::session::GeyserSession;
use crate::util::nbt_map::{Compound, NbtMapExt};
use crate::util::with_namespace;

const POTTERY_PATTERN_COMPONENT: &str = "minecraft:provides_pottery_pattern";
/// Bedrock shows this pattern for all that aren't vanilla
const DEFAULT_PATTERN: &str = "minecraft:shelter_pottery_sherd";
/// The item of a side without a pattern
const DEFAULT_BEDROCK_ITEM: &str = "minecraft:brick";

/// The Bedrock items by the assets of the patterns
///
/// Ported from: `Registries.DECORATED_POT_ASSETS`
static DECORATED_POT_ASSETS: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str(&crate::resources::text("mappings/decorated_pot_patterns.json"))
        .expect("decorated_pot_patterns.json is valid")
});

pub struct DecoratedPotBlockEntityTranslator;

impl BlockEntityTranslator for DecoratedPotBlockEntityTranslator {
    fn translate_tag(
        &self,
        session: &GeyserSession,
        bedrock: &mut Compound,
        java: Option<&Compound>,
        _: BlockState,
    ) {
        let Some(java) = java else { return };
        // Java has them in a map of item stacks, Bedrock in a list of items
        let sherds = java.compound("sherds");
        let registries = session.java_registries();
        let components = session.component_cache().read();
        let sherds = ["back", "left", "right", "front"].map(|side| {
            let stack = sherds.and_then(|sherds| sherds.compound(side));
            let item = stack.and_then(|stack| item_of_stack(&registries, &components, stack));
            Value::String(item.unwrap_or(DEFAULT_BEDROCK_ITEM).to_string())
        });
        bedrock.insert("sherds".into(), Value::List(sherds.into()));
    }
}

/// Ported from: `convertItemStackToBedrockItem`
fn item_of_stack(
    registries: &JavaRegistryProvider,
    components: &ComponentCache,
    stack: &Compound,
) -> Option<&'static str> {
    let patterns = registries.registry(JavaRegistries::DECORATED_POT_PATTERN);
    // The stack may remove the pattern of its item or have another one
    if let Some(patch) = stack.compound("components") {
        if patch.contains_key(&format!("!{POTTERY_PATTERN_COMPONENT}")) {
            return None;
        }
        if let Some(pattern) = patch.string_or_none(POTTERY_PATTERN_COMPONENT) {
            return patterns.get_by_key(pattern).copied();
        }
    }
    let item = registries.registry(JavaRegistries::ITEM).id(stack.string("id"))?;
    pattern_of_item(registries, components, &GeyserItemStack::new(item, 1))
}

/// The Bedrock items of a pot that is an item: back, left, right and front
///
/// Ported from: `convertDecorationItemStackToBedrockItem`, `DecoratedPotItem`
pub fn pot_decorations(
    registries: &JavaRegistryProvider,
    components: &ComponentCache,
    pot: &PotDecorations,
) -> Value {
    let item = |side: &Option<ItemStackTemplate>| {
        let stack = GeyserItemStack::from_template(side.as_ref()?);
        pattern_of_item(registries, components, &stack)
    };
    let sherds = [&pot.back, &pot.left, &pot.right, &pot.front];
    let sherds = sherds.map(|side| Value::String(item(side).unwrap_or(DEFAULT_BEDROCK_ITEM).to_string()));
    Value::List(sherds.into())
}

fn pattern_of_item(
    registries: &JavaRegistryProvider,
    components: &ComponentCache,
    stack: &GeyserItemStack,
) -> Option<&'static str> {
    let identifier = registries.registry(JavaRegistries::ITEM).key(stack.java_id())?;
    let component = DataComponentType::ProvidesPotteryPattern;
    match stack.get_component(identifier, components, component)? {
        DataComponentValue::Int(pattern) => {
            registries.registry(JavaRegistries::DECORATED_POT_PATTERN).get(pattern).copied()
        }
        _ => None,
    }
}

/// The Bedrock item of a pattern. A pattern of the server may look like one of Minecraft, which is
/// why this depends on its asset and not on its key.
pub fn read_decorated_pot_pattern(context: &Context) -> Result<&'static str, String> {
    let asset = context.data_as_map()?.string("asset_id");
    let sherd = DECORATED_POT_ASSETS.get(&*with_namespace(asset));
    Ok(sherd.map_or(DEFAULT_PATTERN, String::as_str))
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::*;
    use crate::registry::populator::DataComponentRegistryPopulator;

    #[tokio::test]
    async fn a_pot_has_a_bedrock_item_on_every_side() {
        DataComponentRegistryPopulator::load_resolvable_components();
        let session = GeyserSession::for_test().await;
        session.java_registry_cache().set_for_test(&[(
            JavaRegistries::DECORATED_POT_PATTERN.name,
            &[
                ("minecraft:heart", None),
                ("other:pattern", Some(compound([("asset_id", string("other:asset"))]))),
                ("other:skull", Some(compound([("asset_id", string("skull_pottery_pattern"))]))),
                ("minecraft:angler", None),
            ],
        )]);
        session.component_cache().write().resolve_components(&session.java_registries());

        let translate = |sherds| {
            let java = map([("sherds", sherds)]);
            let mut tag = translate_with(&session, "decorated_pot", &[], Some(java));
            let Some(Value::List(sherds)) = tag.remove("sherds") else { panic!("{tag:?}") };
            let item = |sherd| match sherd {
                Value::String(sherd) => sherd.strip_prefix("minecraft:").unwrap().to_string(),
                other => panic!("{other:?}"),
            };
            sherds.into_iter().map(item).collect::<Vec<_>>()
        };
        let stack = |id| compound([("id", string(id))]);
        let patched = |component, value| {
            let components = compound([(component, value)]);
            compound([("id", string("minecraft:angler_pottery_sherd")), ("components", components)])
        };

        let front = compound([("front", stack("minecraft:angler_pottery_sherd"))]);
        assert_eq!(translate(front), ["brick", "brick", "brick", "angler_pottery_sherd"]);
        let sherds = compound([
            ("back", patched(POTTERY_PATTERN_COMPONENT, string("other:skull"))),
            ("left", patched(POTTERY_PATTERN_COMPONENT, string("other:pattern"))),
            ("right", patched("!minecraft:provides_pottery_pattern", compound([]))),
            ("front", stack("minecraft:brick")),
        ]);
        assert_eq!(translate(sherds), ["skull_pottery_sherd", "shelter_pottery_sherd", "brick", "brick"]);
        assert_eq!(translate(compound([])), ["brick"; 4]);
    }

    #[test]
    fn all_assets_belong_to_an_item() {
        let item = JavaRegistryProvider::default();
        let items = item.registry(JavaRegistries::ITEM);
        assert_eq!(DECORATED_POT_ASSETS.len(), 23);
        assert!(DECORATED_POT_ASSETS.values().all(|sherd| items.id(sherd).is_some()));
    }
}
