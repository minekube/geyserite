//! Geyser's own built-in custom block/item registrations.
//!
//! Ported from: org/geysermc/geyser/registry/mappings/BuiltInMappings.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/BuiltInMappings.java

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use geyserite_api::block::custom::component::{GeometryComponent, MaterialInstance};
use geyserite_api::block::custom::property::{PropertyType, PropertyValue};
use geyserite_api::block::custom::CustomBlockPermutation;
use geyserite_api::event::lifecycle::{GeyserDefineCustomBlocksEvent, GeyserDefineCustomItemsEvent};
use geyserite_api::item::custom::v2::{CustomItemBedrockOptionsBuilder, CustomItemDefinitionBuilder};
use geyserite_api::{CreativeCategory, Identifier};

use crate::item::custom_v2::{GeyserCustomItemBedrockOptionsBuilder, GeyserCustomItemDefinitionBuilder};
use crate::level::block::{GeyserCustomBlockComponents, GeyserCustomBlockData, GeyserCustomBlockState};

/// Set only while `register_items`/`register_blocks` is running - lets other registration code
/// detect "is this call coming from Geyser's own built-ins" to skip warnings that only make
/// sense for third-party extension registrations.
///
/// Ported from: `BuiltInMappings.REGISTERING`
static REGISTERING: AtomicBool = AtomicBool::new(false);

type PermutationsMapper = Box<dyn Fn(&GeyserCustomBlockState) -> GeyserCustomBlockComponents>;

/// Geyser's own built-in custom block/item registrations.
pub struct BuiltInMappings;

impl BuiltInMappings {
    /// Whether a `BuiltInMappings` registration call is currently in progress.
    ///
    /// Ported from: `BuiltInMappings.isRegistering()`.
    pub fn is_registering() -> bool {
        REGISTERING.load(Ordering::SeqCst)
    }

    /// Registers Geyser's own built-in custom items: furnace minecarts, which don't exist on
    /// Bedrock.
    ///
    /// Ported from: `BuiltInMappings.registerItems(GeyserDefineCustomItemsEvent)`.
    pub fn register_items(event: &mut GeyserDefineCustomItemsEvent) {
        REGISTERING.store(true, Ordering::SeqCst);

        let bedrock_identifier = Identifier::parse("geysermc:furnace_minecart").expect("valid identifier");
        let model = Identifier::minecraft("furnace_minecart").expect("valid identifier");

        let mut options_builder = GeyserCustomItemBedrockOptionsBuilder::default();
        options_builder.icon(Some("minecart_furnace".to_string()));
        options_builder.creative_category(CreativeCategory::Items);
        options_builder.creative_group(Some("itemGroup.name.minecart".to_string()));

        let mut definition_builder = GeyserCustomItemDefinitionBuilder::new(bedrock_identifier, model);
        definition_builder.display_name("item.minecartFurnace.name".to_string());
        definition_builder.bedrock_options(Box::new(options_builder)).expect("valid options");

        let definition =
            Box::new(definition_builder).build().expect("built-in furnace_minecart definition is always valid");
        event
            .register(Identifier::minecraft("furnace_minecart").expect("valid identifier"), definition)
            .expect("built-in furnace_minecart registration cannot fail");

        REGISTERING.store(false, Ordering::SeqCst);
    }

    /// Registers Geyser's own built-in custom blocks: obsidian/crying obsidian's Bedrock-differing
    /// mining speed, brown/red mushroom block + mushroom stem (Bedrock only has one nine-slice
    /// variant per color where Java lets each face toggle independently), and the two test blocks
    /// (`test_block`/`test_instance_block`) that don't exist on Bedrock at all.
    ///
    /// Ported from: `BuiltInMappings.registerBlocks(GeyserDefineCustomBlocksEvent)`.
    pub fn register_blocks(event: &mut GeyserDefineCustomBlocksEvent) {
        if !crate::GeyserImpl::instance().config().gameplay.enable_integrated_pack {
            return;
        }

        REGISTERING.store(true, Ordering::SeqCst);

        // Obsidian and crying obsidian mining speed differ from Java.
        Self::register_block(
            event,
            GeyserCustomBlockData::builder()
                .name("obsidian".to_string())
                .components(
                    GeyserCustomBlockComponents::builder()
                        .tags(HashSet::from([
                            "is_pickaxe_item_destructible".to_string(),
                            "diamond_tier_destructible".to_string(),
                        ]))
                        .destructible_by_mining(50.0)
                        .expect("valid destructible_by_mining")
                        .build(),
                )
                .build()
                .expect("built-in obsidian block is always valid"),
            false,
            None,
        );
        Self::register_block(
            event,
            GeyserCustomBlockData::builder()
                .name("crying_obsidian".to_string())
                .components(
                    GeyserCustomBlockComponents::builder()
                        .tags(HashSet::from([
                            "is_pickaxe_item_destructible".to_string(),
                            "diamond_tier_destructible".to_string(),
                        ]))
                        .destructible_by_mining(50.0)
                        .expect("valid destructible_by_mining")
                        .build(),
                )
                .build()
                .expect("built-in crying_obsidian block is always valid"),
            false,
            None,
        );

        // Bedrock only has brown_mushroom_block and red_mushroom_block with 16 different variants
        // (nine-slice + stem) but Java allows toggling each face individually.
        Self::register_block(
            event,
            GeyserCustomBlockData::builder()
                .name("brown_mushroom_block".to_string())
                .components(
                    GeyserCustomBlockComponents::builder()
                        .destructible_by_mining(0.2)
                        .expect("valid destructible_by_mining")
                        .build(),
                )
                .boolean_property("down".to_string())
                .boolean_property("east".to_string())
                .boolean_property("north".to_string())
                .boolean_property("south".to_string())
                .boolean_property("up".to_string())
                .boolean_property("west".to_string())
                .build()
                .expect("built-in brown_mushroom_block is always valid"),
            false,
            Some(Box::new(Self::mushroom_components_from_state("mushroom_block_inside", "mushroom_block_skin_brown"))),
        );
        Self::register_block(
            event,
            GeyserCustomBlockData::builder()
                .name("red_mushroom_block".to_string())
                .components(
                    GeyserCustomBlockComponents::builder()
                        .destructible_by_mining(0.2)
                        .expect("valid destructible_by_mining")
                        .build(),
                )
                .boolean_property("down".to_string())
                .boolean_property("east".to_string())
                .boolean_property("north".to_string())
                .boolean_property("south".to_string())
                .boolean_property("up".to_string())
                .boolean_property("west".to_string())
                .build()
                .expect("built-in red_mushroom_block is always valid"),
            false,
            Some(Box::new(Self::mushroom_components_from_state("mushroom_block_inside", "mushroom_block_skin_red"))),
        );
        Self::register_block(
            event,
            GeyserCustomBlockData::builder()
                .name("mushroom_stem".to_string())
                .components(
                    GeyserCustomBlockComponents::builder()
                        .destructible_by_mining(0.2)
                        .expect("valid destructible_by_mining")
                        .build(),
                )
                .boolean_property("down".to_string())
                .boolean_property("east".to_string())
                .boolean_property("north".to_string())
                .boolean_property("south".to_string())
                .boolean_property("up".to_string())
                .boolean_property("west".to_string())
                .build()
                .expect("built-in mushroom_stem is always valid"),
            false,
            Some(Box::new(Self::mushroom_components_from_state("mushroom_block_inside", "mushroom_block_skin_stem"))),
        );

        // Test blocks don't exist on Bedrock.
        Self::register_block(
            event,
            GeyserCustomBlockData::builder()
                .name("test_block".to_string())
                .components(
                    GeyserCustomBlockComponents::builder()
                        .destructible_by_mining(f32::MAX)
                        .expect("valid destructible_by_mining")
                        .build(),
                )
                .string_property(
                    "mode".to_string(),
                    vec!["start".to_string(), "log".to_string(), "fail".to_string(), "accept".to_string()],
                )
                .build()
                .expect("built-in test_block is always valid"),
            true,
            None,
        );
        Self::register_block(
            event,
            GeyserCustomBlockData::builder()
                .name("test_instance_block".to_string())
                .components(
                    GeyserCustomBlockComponents::builder()
                        .destructible_by_mining(f32::MAX)
                        .expect("valid destructible_by_mining")
                        .build(),
                )
                .build()
                .expect("built-in test_instance_block is always valid"),
            true,
            None,
        );

        REGISTERING.store(false, Ordering::SeqCst);
    }

    /// Registers `block` (and, for permutation-mapped blocks, one `CustomBlockPermutation` per
    /// property-value combination), plus its Java block-state overrides for every combination -
    /// mirroring Java's `registerBlock`'s combinatorial cross product over `block.properties()`.
    ///
    /// Ported from: `BuiltInMappings.registerBlock(GeyserDefineCustomBlocksEvent, CustomBlockData, boolean, Function)`.
    fn register_block(
        event: &mut GeyserDefineCustomBlocksEvent,
        block: Arc<GeyserCustomBlockData>,
        item: bool,
        permutations_mapper: Option<PermutationsMapper>,
    ) {
        let mut properties: Vec<_> =
            block.properties().iter().map(|(name, property)| (name.clone(), property.clone())).collect();
        properties.sort_by(|(left, _), (right, _)| left.cmp(right));

        let property_count = properties.len();
        let property_values: Vec<Vec<PropertyValue>> =
            properties.iter().map(|(_, property)| property.values().to_vec()).collect();
        let states_count = property_values.iter().map(Vec::len).product::<usize>().max(1);

        let block = if let Some(permutations_mapper) = &permutations_mapper {
            let mut builder = GeyserCustomBlockData::builder()
                .name(block.name().to_string())
                .included_in_creative_inventory(block.included_in_creative_inventory())
                .creative_category(block.creative_category())
                .creative_group(block.creative_group().map(str::to_string));
            if let Some(components) = block.components() {
                builder = builder.components(components.clone());
            }
            for (name, property) in &properties {
                builder = match property.property_type() {
                    PropertyType::Boolean => builder.boolean_property(name.clone()),
                    PropertyType::Integer => builder.int_property(
                        name.clone(),
                        property
                            .values()
                            .iter()
                            .filter_map(|value| match value {
                                PropertyValue::Integer(value) => Some(*value),
                                _ => None,
                            })
                            .collect(),
                    ),
                    PropertyType::String => builder.string_property(
                        name.clone(),
                        property
                            .values()
                            .iter()
                            .filter_map(|value| match value {
                                PropertyValue::String(value) => Some(value.clone()),
                                _ => None,
                            })
                            .collect(),
                    ),
                };
            }

            let mut permutations = Vec::with_capacity(states_count);
            let mut property_indices = vec![0usize; property_count];
            for _ in 0..states_count {
                let mut state_builder = block.block_state_builder();
                let mut condition = String::new();
                for property_index in 0..property_count {
                    let name = &properties[property_index].0;
                    let value = &property_values[property_index][property_indices[property_index]];
                    if property_index != 0 {
                        condition.push_str("&&");
                    }
                    match value {
                        PropertyValue::Boolean(value) => {
                            state_builder = state_builder.boolean_property(name.clone(), *value != 0);
                            if *value == 0 {
                                condition.push('!');
                            }
                            condition.push_str(&format!("query.block_property('{name}')"));
                        }
                        PropertyValue::Integer(value) => {
                            state_builder = state_builder.int_property(name.clone(), *value);
                            condition.push_str(&format!("query.block_property('{name}')=={value}"));
                        }
                        PropertyValue::String(value) => {
                            state_builder = state_builder.string_property(name.clone(), value.clone());
                            condition.push_str(&format!("query.block_property('{name}')=='{value}'"));
                        }
                    }
                }
                let state = state_builder.build().expect("built-in block state permutation is always valid");
                let components = permutations_mapper(&state);
                permutations.push(CustomBlockPermutation::new(Box::new(components), condition));

                for property_index in (0..property_count).rev() {
                    property_indices[property_index] += 1;
                    if property_indices[property_index] < property_values[property_index].len().max(1) {
                        break;
                    }
                    property_indices[property_index] = 0;
                }
            }

            builder.permutations(permutations).build().expect("built-in block with permutations is always valid")
        } else {
            block
        };

        event.register(block.clone()).expect("built-in block registration cannot fail");
        if item {
            event
                .register_item_override(format!("minecraft:{}", block.name()), block.clone())
                .expect("built-in item override registration cannot fail");
        }

        let mut property_indices = vec![0usize; property_count];
        for _ in 0..states_count {
            let mut state_builder = block.block_state_builder();
            let mut java_state = format!("minecraft:{}", block.name());
            if property_count != 0 {
                java_state.push('[');
            }
            for property_index in 0..property_count {
                let name = &properties[property_index].0;
                let value = &property_values[property_index][property_indices[property_index]];
                if property_index != 0 {
                    java_state.push(',');
                }
                java_state.push_str(name);
                java_state.push('=');
                match value {
                    PropertyValue::Boolean(value) => {
                        state_builder = state_builder.boolean_property(name.clone(), *value != 0);
                        java_state.push_str(&(*value != 0).to_string());
                    }
                    PropertyValue::Integer(value) => {
                        state_builder = state_builder.int_property(name.clone(), *value);
                        java_state.push_str(&value.to_string());
                    }
                    PropertyValue::String(value) => {
                        state_builder = state_builder.string_property(name.clone(), value.clone());
                        java_state.push_str(value);
                    }
                }
            }
            if property_count != 0 {
                java_state.push(']');
            }

            let state = state_builder.build().expect("built-in block state override is always valid");
            event
                .register_override_by_identifier(java_state, Box::new(state))
                .expect("built-in override registration cannot fail");

            for property_index in (0..property_count).rev() {
                property_indices[property_index] += 1;
                if property_indices[property_index] < property_values[property_index].len().max(1) {
                    break;
                }
                property_indices[property_index] = 0;
            }
        }
    }

    /// Builds a mushroom-block-family's per-state material instances: the majority face texture
    /// (inside/outside) becomes the fallback (`"*"`), and only faces disagreeing with the majority
    /// get their own explicit material instance.
    ///
    /// Ported from: `BuiltInMappings.mushroomComponentsFromState(String, String)`.
    fn mushroom_components_from_state(
        inside_texture: &'static str,
        outside_texture: &'static str,
    ) -> impl Fn(&GeyserCustomBlockState) -> GeyserCustomBlockComponents {
        move |state: &GeyserCustomBlockState| {
            let outside_count = state
                .properties()
                .values()
                .filter(|value| matches!(value, PropertyValue::Boolean(value) if *value != 0))
                .count();
            let fallback_outside = outside_count > 3;

            // Lit like the vanilla block, a cube without these looks the same from all sides
            let material = |outside| {
                MaterialInstance::builder()
                    .texture(Some(if outside { outside_texture } else { inside_texture }.to_string()))
                    .ambient_occlusion_exponent(1.0)
                    .expect("1 is allowed")
                    .face_dimming(true)
                    .build()
            };
            let mut builder = GeyserCustomBlockComponents::builder()
                .geometry(GeometryComponent::builder().identifier("minecraft:geometry.full_block".to_string()).build())
                .material_instance("*".to_string(), material(fallback_outside));

            for (name, value) in state.properties() {
                let outside = matches!(value, PropertyValue::Boolean(value) if *value != 0);
                if outside != fallback_outside {
                    builder = builder.material_instance(name.clone(), material(outside));
                }
            }

            builder.build()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geyserite_api::block::custom::component::CustomBlockComponents as _;

    #[test]
    fn is_registering_defaults_to_false() {
        assert!(!BuiltInMappings::is_registering());
    }

    #[test]
    fn register_items_registers_furnace_minecart() {
        use crate::registry::populator::custom_item::CustomItemRegistry;
        use std::sync::Arc;

        let registry = Arc::new(CustomItemRegistry::default());
        let mut event = GeyserDefineCustomItemsEvent::new(registry.clone());
        BuiltInMappings::register_items(&mut event);

        let model = Identifier::minecraft("furnace_minecart").unwrap();
        let all = geyserite_api::event::lifecycle::CustomItemDefinitionRegistrar::definitions(registry.as_ref());
        let definitions = &all[&model];
        assert_eq!(definitions.len(), 1);
        assert_eq!(definitions[0].bedrock_identifier(), &Identifier::parse("geysermc:furnace_minecart").unwrap());
        assert_eq!(definitions[0].display_name(), "item.minecartFurnace.name");
        assert_eq!(definitions[0].icon(), "minecart_furnace");
        assert_eq!(definitions[0].bedrock_options().creative_category(), CreativeCategory::Items);
        assert_eq!(definitions[0].bedrock_options().creative_group(), Some("itemGroup.name.minecart"));
        assert!(!BuiltInMappings::is_registering());
    }

    #[derive(Default)]
    struct MockBlockRegistrar {
        registered: std::sync::Mutex<Vec<Arc<dyn geyserite_api::block::custom::CustomBlockData>>>,
        item_overrides: std::sync::Mutex<Vec<(String, Arc<dyn geyserite_api::block::custom::CustomBlockData>)>>,
        state_overrides: std::sync::Mutex<Vec<(String, Box<dyn geyserite_api::block::custom::CustomBlockState>)>>,
    }

    impl geyserite_api::event::lifecycle::CustomBlockDefinitionRegistrar for MockBlockRegistrar {
        fn register(
            &self,
            custom_block_data: Arc<dyn geyserite_api::block::custom::CustomBlockData>,
        ) -> Result<(), String> {
            self.registered.lock().unwrap().push(custom_block_data);
            Ok(())
        }

        fn register_override_by_identifier(
            &self,
            java_identifier: String,
            custom_block_state: Box<dyn geyserite_api::block::custom::CustomBlockState>,
        ) -> Result<(), String> {
            self.state_overrides.lock().unwrap().push((java_identifier, custom_block_state));
            Ok(())
        }

        fn register_item_override(
            &self,
            java_identifier: String,
            custom_block_data: Arc<dyn geyserite_api::block::custom::CustomBlockData>,
        ) -> Result<(), String> {
            self.item_overrides.lock().unwrap().push((java_identifier, custom_block_data));
            Ok(())
        }

        fn register_override_by_state(
            &self,
            _java_block_state: Box<dyn geyserite_api::block::custom::nonvanilla::JavaBlockState>,
            _custom_block_state: Box<dyn geyserite_api::block::custom::CustomBlockState>,
        ) -> Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn register_block_without_properties_registers_one_block_and_one_override() {
        let registrar = Arc::new(MockBlockRegistrar::default());
        let mut event = GeyserDefineCustomBlocksEvent::new(registrar.clone());

        let block = GeyserCustomBlockData::builder().name("obsidian".to_string()).build().unwrap();
        BuiltInMappings::register_block(&mut event, block, false, None);

        assert_eq!(registrar.registered.lock().unwrap().len(), 1);
        assert!(registrar.item_overrides.lock().unwrap().is_empty());
        let overrides = registrar.state_overrides.lock().unwrap();
        assert_eq!(overrides.len(), 1);
        assert_eq!(overrides[0].0, "minecraft:obsidian");
    }

    #[test]
    fn register_block_with_item_override_registers_item_override_using_minecraft_namespace() {
        let registrar = Arc::new(MockBlockRegistrar::default());
        let mut event = GeyserDefineCustomBlocksEvent::new(registrar.clone());

        let block = GeyserCustomBlockData::builder().name("test_instance_block".to_string()).build().unwrap();
        BuiltInMappings::register_block(&mut event, block, true, None);

        let item_overrides = registrar.item_overrides.lock().unwrap();
        assert_eq!(item_overrides.len(), 1);
        assert_eq!(item_overrides[0].0, "minecraft:test_instance_block");
    }

    #[test]
    fn register_block_with_boolean_properties_registers_full_cross_product() {
        let registrar = Arc::new(MockBlockRegistrar::default());
        let mut event = GeyserDefineCustomBlocksEvent::new(registrar.clone());

        let block = GeyserCustomBlockData::builder()
            .name("brown_mushroom_block".to_string())
            .boolean_property("down".to_string())
            .boolean_property("up".to_string())
            .build()
            .unwrap();
        BuiltInMappings::register_block(
            &mut event,
            block,
            false,
            Some(Box::new(BuiltInMappings::mushroom_components_from_state("inside", "outside"))),
        );

        // Two boolean properties -> 4 permutations/overrides, sorted alphabetically (down, up).
        let overrides = registrar.state_overrides.lock().unwrap();
        assert_eq!(overrides.len(), 4);
        let identifiers: HashSet<_> = overrides.iter().map(|(id, _)| id.clone()).collect();
        assert!(identifiers.contains("minecraft:brown_mushroom_block[down=false,up=false]"));
        assert!(identifiers.contains("minecraft:brown_mushroom_block[down=false,up=true]"));
        assert!(identifiers.contains("minecraft:brown_mushroom_block[down=true,up=false]"));
        assert!(identifiers.contains("minecraft:brown_mushroom_block[down=true,up=true]"));

        let registered = registrar.registered.lock().unwrap();
        assert_eq!(registered.len(), 1);
        assert_eq!(registered[0].permutations().len(), 4);
    }

    #[test]
    fn mushroom_components_uses_minority_faces_as_explicit_overrides() {
        let block = GeyserCustomBlockData::builder()
            .name("brown_mushroom_block".to_string())
            .boolean_property("down".to_string())
            .boolean_property("east".to_string())
            .boolean_property("north".to_string())
            .boolean_property("south".to_string())
            .boolean_property("up".to_string())
            .boolean_property("west".to_string())
            .build()
            .unwrap();

        // Only "up" faces outward (true) - the majority (5/6) face inward (false), so "inside"
        // is the fallback and "up" gets its own explicit material instance.
        let state = block
            .block_state_builder()
            .boolean_property("down".to_string(), false)
            .boolean_property("east".to_string(), false)
            .boolean_property("north".to_string(), false)
            .boolean_property("south".to_string(), false)
            .boolean_property("up".to_string(), true)
            .boolean_property("west".to_string(), false)
            .build()
            .unwrap();

        let components = BuiltInMappings::mushroom_components_from_state("inside", "outside")(&state);
        assert_eq!(components.material_instances().len(), 2);
        assert_eq!(components.material_instances().get("*").unwrap().texture(), Some("inside"));
        assert_eq!(components.material_instances().get("up").unwrap().texture(), Some("outside"));
        for material in components.material_instances().values() {
            assert!(material.face_dimming() && material.ambient_occlusion_exponent() == 1.0);
        }
    }

    #[test]
    fn mushroom_components_falls_back_to_outside_when_more_than_three_faces_are_outward() {
        let block = GeyserCustomBlockData::builder()
            .name("brown_mushroom_block".to_string())
            .boolean_property("down".to_string())
            .boolean_property("east".to_string())
            .boolean_property("north".to_string())
            .boolean_property("south".to_string())
            .boolean_property("up".to_string())
            .boolean_property("west".to_string())
            .build()
            .unwrap();

        // Java's fallback rule is a fixed `outsideCount > 3` threshold (matching the mushroom
        // family's fixed 6 faces): 4 outward faces here flips the fallback to "outside", leaving
        // the remaining 2 inward faces ("north", "west") as the explicit minority overrides.
        let state = block
            .block_state_builder()
            .boolean_property("down".to_string(), true)
            .boolean_property("east".to_string(), true)
            .boolean_property("north".to_string(), false)
            .boolean_property("south".to_string(), true)
            .boolean_property("up".to_string(), true)
            .boolean_property("west".to_string(), false)
            .build()
            .unwrap();

        let components = BuiltInMappings::mushroom_components_from_state("inside", "outside")(&state);
        assert_eq!(components.material_instances().get("*").unwrap().texture(), Some("outside"));
        assert_eq!(components.material_instances().get("north").unwrap().texture(), Some("inside"));
        assert_eq!(components.material_instances().get("west").unwrap().texture(), Some("inside"));
    }
}
