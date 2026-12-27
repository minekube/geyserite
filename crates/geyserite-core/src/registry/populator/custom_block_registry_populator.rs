//! Custom-block staged registry population.
//!
//! Ported from: org/geysermc/geyser/registry/populator/CustomBlockRegistryPopulator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/CustomBlockRegistryPopulator.java

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};

use parking_lot::RwLock;

use crate::level::block::java_block::NonVanillaBlocks;
use crate::level::block::BlockState;
use crate::level::physics::BoundingBox;
use crate::registry::mappings::mappings_config_reader::MappingsConfigReader;
use crate::registry::mappings::MappingsType;
use crate::registry::BlockRegistries;
use crate::translator::collision::BlockCollision;
use crate::GeyserImpl;
use geyserite_api::block::custom::component::{BoxComponent, CustomBlockComponents};
use geyserite_api::block::custom::nonvanilla::JavaBlockState;
use geyserite_api::block::custom::property::{CustomBlockProperty, PropertyType, PropertyValue};
use geyserite_api::block::custom::{CustomBlockData, CustomBlockState};
use geyserite_api::event::lifecycle::{CustomBlockDefinitionRegistrar, GeyserDefineCustomBlocksEvent};
use geyserite_api::CreativeCategory;
use valence_nbt as vnbt;

/// A block state of a mod and the custom block it is on Bedrock
type NonVanillaStateOverride = (Arc<dyn JavaBlockState>, Arc<dyn CustomBlockState>);

#[derive(Default)]
struct CustomBlockRegistry {
    blocks: Vec<Arc<dyn CustomBlockData>>,
    item_overrides: HashMap<String, Arc<dyn CustomBlockData>>,
    /// Java-state-identifier-keyed overrides registered through the event, queued until the Java
    /// block-state registry exists to resolve identifiers into IDs (Java's `BLOCK_STATE_OVERRIDES_QUEUE`).
    queued_state_overrides: HashMap<String, Arc<dyn CustomBlockState>>,
    /// How the blocks of mods look
    non_vanilla_state_overrides: Vec<NonVanillaStateOverride>,
    vanilla_state_overrides: HashMap<i32, Arc<dyn CustomBlockState>>,
    populated_stages: Vec<Stage>,
}

fn registry() -> &'static RwLock<CustomBlockRegistry> {
    static REGISTRY: OnceLock<RwLock<CustomBlockRegistry>> = OnceLock::new();
    REGISTRY.get_or_init(|| RwLock::new(CustomBlockRegistry::default()))
}

/// Registrar fed to `GeyserDefineCustomBlocksEvent`, backed by the module-level [`registry`]
/// singleton. Applies the same validation Java's anonymous event impl does in
/// `CustomBlockRegistryPopulator.populateBedrock()`.
struct CustomBlockEventRegistrar;

impl CustomBlockDefinitionRegistrar for CustomBlockEventRegistrar {
    fn register(&self, custom_block_data: Arc<dyn CustomBlockData>) -> Result<(), String> {
        if custom_block_data.name().is_empty() {
            return Err("Custom block name must have at least 1 character.".to_string());
        }
        if custom_block_data.name().chars().next().is_some_and(|c| c.is_ascii_digit()) {
            return Err(format!("Custom block can not start with a digit. Name: {}", custom_block_data.name()));
        }

        let mut registry = registry().write();
        if registry.blocks.iter().any(|block| block.identifier() == custom_block_data.identifier()) {
            return Err(format!(
                "Another custom block was already registered under the identifier: {}",
                custom_block_data.identifier()
            ));
        }
        registry.blocks.push(custom_block_data);
        Ok(())
    }

    fn register_override_by_identifier(
        &self,
        java_identifier: String,
        custom_block_state: Box<dyn CustomBlockState>,
    ) -> Result<(), String> {
        let custom_block_state: Arc<dyn CustomBlockState> = Arc::from(custom_block_state);
        let mut registry = registry().write();
        if !registry.blocks.iter().any(|block| block.identifier() == custom_block_state.block().identifier()) {
            return Err(format!("Custom block is unregistered. Name: {}", custom_block_state.name()));
        }
        // Matches Java's queue Map: last registration for a given Java identifier wins.
        registry.queued_state_overrides.insert(java_identifier, custom_block_state);
        Ok(())
    }

    fn register_item_override(
        &self,
        java_identifier: String,
        custom_block_data: Arc<dyn CustomBlockData>,
    ) -> Result<(), String> {
        let mut registry = registry().write();
        if !registry.blocks.iter().any(|block| block.identifier() == custom_block_data.identifier()) {
            return Err(format!("Custom block is unregistered. Name: {}", custom_block_data.name()));
        }
        registry.item_overrides.insert(java_identifier, custom_block_data);
        Ok(())
    }

    fn register_override_by_state(
        &self,
        java_block_state: Box<dyn JavaBlockState>,
        custom_block_state: Box<dyn CustomBlockState>,
    ) -> Result<(), String> {
        let custom_block_state: Arc<dyn CustomBlockState> = Arc::from(custom_block_state);
        let mut registry = registry().write();
        if !registry.blocks.iter().any(|block| block.identifier() == custom_block_state.block().identifier()) {
            return Err(format!("Custom block is unregistered. Name: {}", custom_block_state.name()));
        }
        registry.non_vanilla_state_overrides.push((Arc::from(java_block_state), custom_block_state));
        Ok(())
    }
}

/// Population stages used by [`CustomBlockRegistryPopulator`]. Their ordering is deliberately
/// kept identical to `BlockRegistries.populate()` in Java Geyser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Definition,
    VanillaRegistration,
    NonVanillaRegistration,
    CustomRegistration,
}

/// Custom block IDs start here and count up.
pub(crate) const START_OFFSET: i32 = 10000;

/// Registers mapping-defined custom blocks and their Java-state substitutions.
pub struct CustomBlockRegistryPopulator;

impl CustomBlockRegistryPopulator {
    /// Runs one Java-equivalent population stage.
    pub fn populate(stage: Stage) {
        if !GeyserImpl::instance().config().gameplay.enable_custom_content {
            tracing::debug!(?stage, "Custom content disabled; skipping custom block population");
            return;
        }

        match stage {
            Stage::Definition => {
                // The built-in blocks and those of extensions
                *registry().write() = CustomBlockRegistry::default();
                // `try_instance` rather than the panicking accessor: tests exercise this stage
                // without a full Geyser instance, matching how this function is already only
                // reachable through `enable_custom_content()`'s own default-config fallback.
                if let Some(geyser) = crate::geyser::Geyser::try_instance() {
                    let mut event = GeyserDefineCustomBlocksEvent::new(Arc::new(CustomBlockEventRegistrar));
                    geyserite_api::EventBus::fire(geyser.event_bus().as_ref(), &mut event);
                }
            }
            Stage::VanillaRegistration => Self::populate_vanilla(),
            Stage::NonVanillaRegistration => {
                if let Err(error) = Self::populate_non_vanilla() {
                    // Java doesn't start then either. With wrong IDs every block could be wrong.
                    panic!("{error}");
                }
            }
            Stage::CustomRegistration => {
                let count = registry().read().blocks.len();
                if count > 0 {
                    tracing::info!("Registered {count} custom blocks.");
                }
            }
        }
        registry().write().populated_stages.push(stage);
    }

    /// Tells Geyser about the blocks that the Java server has from mods
    fn populate_non_vanilla() -> Result<(), String> {
        let overrides = Self::non_vanilla_state_overrides();
        if overrides.is_empty() {
            return Ok(());
        }
        NonVanillaBlocks::new(overrides.iter().map(|(state, _)| state.as_ref()))?.register();
        for (state, _) in &overrides {
            let boxes = state
                .collision()
                .iter()
                .map(|it| BoundingBox::new(it.middle_x, it.middle_y, it.middle_z, it.size_x, it.size_y, it.size_z));
            // This happens once, and then they are needed as long as the program runs
            let boxes: &'static [_] = Vec::leak(boxes.collect());
            BlockRegistries::collisions().insert(state.java_id(), BlockCollision::known(boxes, None, false));
        }
        tracing::info!("Registered {} non-vanilla block overrides.", overrides.len());
        Ok(())
    }

    /// Resolves event-registered state overrides into their Java runtime IDs, then layers
    /// mapping-file-defined blocks/overrides on top - matches the exact order of Java's
    /// `populateVanilla()`: the event's queue resolves (and warns on same-ID collisions) first,
    /// then mapping files add further blocks/overrides, silently winning any conflict.
    fn populate_vanilla() {
        let state_id = |state: &str| BlockState::by_identifier(state).map(|state| state.java_id());
        let queued_state_overrides: Vec<(String, Arc<dyn CustomBlockState>)> = {
            let registry = registry().read();
            registry
                .queued_state_overrides
                .iter()
                .map(|(identifier, state)| (identifier.clone(), Arc::clone(state)))
                .collect()
        };

        let mut resolved_overrides: HashMap<i32, Arc<dyn CustomBlockState>> = HashMap::new();
        for (java_identifier, state) in queued_state_overrides {
            let Some(java_id) = state_id(&java_identifier) else {
                tracing::warn!(%java_identifier, "Custom block state override could not be registered as it is not a valid block state");
                continue;
            };
            if let Some(old_state) = resolved_overrides.insert(java_id, Arc::clone(&state)) {
                tracing::warn!(
                    %java_identifier,
                    old_override = old_state.name(),
                    new_override = state.name(),
                    "Duplicate block state override for Java identifier"
                );
            }
        }

        let mut identifiers: HashSet<String> =
            registry().read().blocks.iter().map(|block| block.identifier().to_owned()).collect();
        let mut mappings = Vec::new();
        MappingsConfigReader::load_custom_mappings_from_json(&MappingsType::blocks(), &mut |_, mapping| {
            let identifier = mapping.data.identifier();
            if !identifiers.insert(identifier.to_owned()) {
                return Err(format!("Another custom block was already registered under the identifier: {identifier}"));
            }
            mappings.push(mapping);
            Ok(())
        });

        let mut registry = registry().write();
        for skull in BlockRegistries::sorted_custom_skulls() {
            registry.blocks.push(skull.block.clone());
        }
        for mapping in mappings {
            registry.blocks.push(Arc::clone(&mapping.data) as Arc<dyn CustomBlockData>);
            if mapping.override_item {
                registry
                    .item_overrides
                    .insert(mapping.java_identifier.clone(), Arc::clone(&mapping.data) as Arc<dyn CustomBlockData>);
            }
            for (java_state, custom_state) in mapping.states {
                let Some(java_id) = state_id(&java_state) else {
                    // The reader normally validates this; retain Java's defensive behavior for
                    // mappings supplied by a future reader implementation.
                    tracing::warn!(%java_state, "Skipping custom mapping for unknown Java block state");
                    continue;
                };
                resolved_overrides.insert(java_id, Arc::new(custom_state));
            }
        }

        if !resolved_overrides.is_empty() {
            tracing::info!("Registered {} custom block overrides.", resolved_overrides.len());
        }
        registry.vanilla_state_overrides = resolved_overrides;
        if !registry.item_overrides.is_empty() {
            tracing::info!("Registered {} custom block item overrides.", registry.item_overrides.len());
        }
    }

    /// Java runtime state ID -> custom Bedrock state substitutions assembled during the vanilla
    /// registration stage. The palette builder consumes this before serializing StartGame data.
    pub(crate) fn vanilla_state_overrides() -> HashMap<i32, Arc<dyn CustomBlockState>> {
        registry().read().vanilla_state_overrides.clone()
    }

    /// Ported from: `BlockRegistries.NON_VANILLA_BLOCK_STATE_OVERRIDES`
    pub(crate) fn non_vanilla_state_overrides() -> Vec<NonVanillaStateOverride> {
        registry().read().non_vanilla_state_overrides.clone()
    }

    /// Custom block definitions that must be emitted through StartGame block properties.
    pub(crate) fn registered_blocks() -> Vec<Arc<dyn CustomBlockData>> {
        registry().read().blocks.clone()
    }

    /// Java items that are shown as a custom block
    ///
    /// Ported from: `BlockRegistries.CUSTOM_BLOCK_ITEM_OVERRIDES`
    pub(crate) fn item_overrides() -> std::collections::BTreeMap<String, Arc<dyn CustomBlockData>> {
        registry().read().item_overrides.clone().into_iter().collect()
    }

    /// A block's properties in the one order used for both its declaration and its palette states.
    /// The client numbers the states in the declared order, so the two must never differ.
    fn ordered_properties(block: &dyn CustomBlockData) -> Vec<&CustomBlockProperty> {
        let mut properties: Vec<_> = block.properties().values().collect();
        properties.sort_by_key(|property| property.name());
        properties
    }

    /// Every state of a custom block as a palette entry, the first property changing fastest.
    ///
    /// Ported from: `CustomBlockRegistryPopulator.generateCustomBlockStates(...)`.
    pub(crate) fn custom_block_states(block: &dyn CustomBlockData) -> Vec<vnbt::Compound> {
        let properties = Self::ordered_properties(block);
        let total: usize = properties.iter().map(|property| property.values().len()).product();
        (0..total)
            .map(|mut index| {
                let mut states = vnbt::Compound::new();
                for property in &properties {
                    let values = property.values();
                    let value = match &values[index % values.len()] {
                        PropertyValue::Boolean(value) => vnbt::Value::Byte(*value as i8),
                        PropertyValue::Integer(value) => vnbt::Value::Int(*value),
                        PropertyValue::String(value) => vnbt::Value::String(value.clone()),
                    };
                    states.insert(property.name().to_string(), value);
                    index /= values.len();
                }
                let mut entry = vnbt::Compound::new();
                entry.insert("name".to_string(), vnbt::Value::String(block.identifier().to_string()));
                entry.insert("states".to_string(), vnbt::Value::Compound(states));
                entry
            })
            .collect()
    }

    /// Produces Java's `BlockPropertyData` NBT payload (without its identifier). This is kept
    /// alongside staged registration so palette entries and the declaration cannot diverge.
    pub(crate) fn block_property_data(
        block: &dyn CustomBlockData,
        block_id: i32,
        protocol_version: i32,
    ) -> vnbt::Compound {
        let permutations = block
            .permutations()
            .iter()
            .map(|permutation| {
                let mut entry = vnbt::Compound::new();
                entry.insert(
                    "components".to_string(),
                    vnbt::Value::Compound(Self::components_nbt(permutation.components.as_ref(), protocol_version)),
                );
                entry.insert("condition".to_string(), vnbt::Value::String(permutation.condition.clone()));
                entry
            })
            .collect();
        let properties = Self::ordered_properties(block)
            .into_iter()
            .map(|property| {
                let mut entry = vnbt::Compound::new();
                entry.insert("name".to_string(), vnbt::Value::String(property.name().to_string()));
                let values = match property.property_type() {
                    PropertyType::Boolean => vnbt::List::Byte(vec![0, 1]),
                    PropertyType::Integer => vnbt::List::Int(
                        property
                            .values()
                            .iter()
                            .filter_map(|value| match value {
                                PropertyValue::Integer(value) => Some(*value),
                                _ => None,
                            })
                            .collect(),
                    ),
                    PropertyType::String => vnbt::List::String(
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
                entry.insert("enum".to_string(), vnbt::Value::List(values));
                entry
            })
            .collect();
        let mut menu_category = vnbt::Compound::new();
        menu_category.insert(
            "category".to_string(),
            vnbt::Value::String(
                block.creative_category().unwrap_or(CreativeCategory::None).internal_name().to_string(),
            ),
        );
        menu_category
            .insert("group".to_string(), vnbt::Value::String(block.creative_group().unwrap_or_default().to_string()));
        menu_category.insert("is_hidden_in_commands".to_string(), vnbt::Value::Byte(0));
        let mut vanilla_data = vnbt::Compound::new();
        vanilla_data.insert("block_id".to_string(), vnbt::Value::Int(block_id));
        let mut result = vnbt::Compound::new();
        result.insert(
            "components".to_string(),
            vnbt::Value::Compound(
                block
                    .components()
                    .map(|components| Self::components_nbt(components, protocol_version))
                    .unwrap_or_default(),
            ),
        );
        result.insert("menu_category".to_string(), vnbt::Value::Compound(menu_category));
        result.insert("molangVersion".to_string(), vnbt::Value::Int(1));
        result.insert("permutations".to_string(), vnbt::Value::List(vnbt::List::Compound(permutations)));
        result.insert("properties".to_string(), vnbt::Value::List(vnbt::List::Compound(properties)));
        result.insert("vanilla_block_data".to_string(), vnbt::Value::Compound(vanilla_data));
        result
    }

    fn components_nbt(components: &dyn CustomBlockComponents, protocol_version: i32) -> vnbt::Compound {
        let mut result = vnbt::Compound::new();
        if let Some(display_name) = components.display_name() {
            let mut value = vnbt::Compound::new();
            value.insert("value".to_string(), vnbt::Value::String(display_name.to_string()));
            result.insert("minecraft:display_name".to_string(), vnbt::Value::Compound(value));
        }
        if let Some(selection_box) = components.selection_box() {
            result.insert("minecraft:selection_box".to_string(), vnbt::Value::Compound(Self::box_nbt(selection_box)));
        }
        if !components.collision_boxes().is_empty() {
            result.insert(
                "minecraft:collision_box".to_string(),
                vnbt::Value::Compound(Self::collision_boxes_nbt(components.collision_boxes(), protocol_version)),
            );
        }
        if let Some(geometry) = components.geometry() {
            let mut value = vnbt::Compound::new();
            value.insert("identifier".to_string(), vnbt::Value::String(geometry.identifier().to_string()));
            if let Some(bones) = geometry.bone_visibility() {
                let mut visibility = vnbt::Compound::new();
                for (name, value) in bones {
                    visibility.insert(name.clone(), vnbt::Value::String(value.clone()));
                }
                value.insert("bone_visibility".to_string(), vnbt::Value::Compound(visibility));
            }
            if let Some(culling) = geometry.culling() {
                value.insert("culling".to_string(), vnbt::Value::String(culling.to_string()));
            }
            if let Some(culling_layer) = geometry.culling_layer() {
                value.insert("culling_layer".to_string(), vnbt::Value::String(culling_layer.to_string()));
            }
            result.insert("minecraft:geometry".to_string(), vnbt::Value::Compound(value));
        }
        if !components.material_instances().is_empty() {
            let mut materials = vnbt::Compound::new();
            for (name, material) in components.material_instances() {
                let mut entry = vnbt::Compound::new();
                // Bedrock stopped accepting a byte here in 1.26.20; it must be a float
                let ambient_occlusion = material.ambient_occlusion_exponent();
                entry.insert("ambient_occlusion".to_string(), vnbt::Value::Float(ambient_occlusion));
                let flags = i8::from(material.face_dimming())
                    | i8::from(material.isotropic()) << 1
                    | i8::from(material.texture_variation()) << 2
                    | i8::from(material.alpha_masked_tint()) << 3;
                entry.insert("packed_bools".to_string(), vnbt::Value::Byte(flags));
                if let Some(render_method) = material.render_method() {
                    entry.insert("render_method".to_string(), vnbt::Value::String(render_method.to_string()));
                }
                if let Some(tint_method) = material.tint_method() {
                    entry.insert("tint_method".to_string(), vnbt::Value::String(tint_method.to_string()));
                }
                if let Some(texture) = material.texture() {
                    entry.insert("texture".to_string(), vnbt::Value::String(texture.to_string()));
                }
                materials.insert(name.clone(), vnbt::Value::Compound(entry));
            }
            let mut material_instances = vnbt::Compound::new();
            material_instances.insert("mappings".to_string(), vnbt::Value::Compound(vnbt::Compound::new()));
            material_instances.insert("materials".to_string(), vnbt::Value::Compound(materials));
            result.insert("minecraft:material_instances".to_string(), vnbt::Value::Compound(material_instances));
        }
        if let Some(placement_filter) = components.placement_filter() {
            let conditions = placement_filter
                .iter()
                .map(|condition| {
                    let allowed_faces = condition.allowed_faces().iter().fold(0u8, |faces, face| {
                        faces
                            | match face {
                                geyserite_api::block::custom::component::Face::Down => 1,
                                geyserite_api::block::custom::component::Face::Up => 2,
                                geyserite_api::block::custom::component::Face::North => 4,
                                geyserite_api::block::custom::component::Face::South => 8,
                                geyserite_api::block::custom::component::Face::West => 16,
                                geyserite_api::block::custom::component::Face::East => 32,
                            }
                    });
                    let filters = condition
                        .block_filters()
                        .iter()
                        .map(|(value, kind)| {
                            let mut filter = vnbt::Compound::new();
                            match kind {
                                geyserite_api::block::custom::component::BlockFilterType::Block => {
                                    filter.insert("name".to_string(), vnbt::Value::String(value.clone()));
                                }
                                geyserite_api::block::custom::component::BlockFilterType::Tag => {
                                    filter.insert("tags".to_string(), vnbt::Value::String(value.clone()));
                                    filter.insert("tags_version".to_string(), vnbt::Value::Int(6));
                                }
                            }
                            filter
                        })
                        .collect();
                    let mut entry = vnbt::Compound::new();
                    entry.insert("allowed_faces".to_string(), vnbt::Value::Byte(allowed_faces as i8));
                    entry.insert("block_filters".to_string(), vnbt::Value::List(vnbt::List::Compound(filters)));
                    entry
                })
                .collect();
            let mut value = vnbt::Compound::new();
            value.insert("conditions".to_string(), vnbt::Value::List(vnbt::List::Compound(conditions)));
            result.insert("minecraft:placement_filter".to_string(), vnbt::Value::Compound(value));
        }
        if let Some(value) = components.destructible_by_mining() {
            result.insert(
                "minecraft:destructible_by_mining".to_string(),
                vnbt::Value::Compound(vnbt::Compound::from_iter([("value".to_string(), vnbt::Value::Float(value))])),
            );
        }
        if let Some(value) = components.friction() {
            result.insert(
                "minecraft:friction".to_string(),
                vnbt::Value::Compound(vnbt::Compound::from_iter([("value".to_string(), vnbt::Value::Float(value))])),
            );
        }
        if let Some(value) = components.light_emission() {
            result.insert(
                "minecraft:light_emission".to_string(),
                vnbt::Value::Compound(vnbt::Compound::from_iter([(
                    "emission".to_string(),
                    vnbt::Value::Byte(value as i8),
                )])),
            );
        }
        if let Some(value) = components.light_dampening() {
            result.insert(
                "minecraft:light_dampening".to_string(),
                vnbt::Value::Compound(vnbt::Compound::from_iter([(
                    "lightLevel".to_string(),
                    vnbt::Value::Byte(value as i8),
                )])),
            );
        }
        if let Some(value) = components.transformation() {
            let mut transformation = vnbt::Compound::new();
            transformation.insert("RX".to_string(), vnbt::Value::Int(value.rx.rem_euclid(360) / 90));
            transformation.insert("RY".to_string(), vnbt::Value::Int(value.ry.rem_euclid(360) / 90));
            transformation.insert("RZ".to_string(), vnbt::Value::Int(value.rz.rem_euclid(360) / 90));
            transformation.insert("SX".to_string(), vnbt::Value::Float(value.sx));
            transformation.insert("SY".to_string(), vnbt::Value::Float(value.sy));
            transformation.insert("SZ".to_string(), vnbt::Value::Float(value.sz));
            transformation.insert("TX".to_string(), vnbt::Value::Float(value.tx));
            transformation.insert("TY".to_string(), vnbt::Value::Float(value.ty));
            transformation.insert("TZ".to_string(), vnbt::Value::Float(value.tz));
            result.insert("minecraft:transformation".to_string(), vnbt::Value::Compound(transformation));
        }
        if components.place_air() {
            result.insert(
                "minecraft:on_player_placing".to_string(),
                vnbt::Value::Compound(vnbt::Compound::from_iter([(
                    "triggerType".to_string(),
                    vnbt::Value::String("geyser:place_event".to_string()),
                )])),
            );
        }
        // What BDS sends for a block with an onPlayerInteract event. The client then predicts the
        // interaction, so the arm of the player swings.
        if components.interactable() {
            result.insert(
                "minecraft:custom_components".to_string(),
                vnbt::Value::Compound(vnbt::Compound::from_iter([(
                    "hasPlayerInteract".to_string(),
                    vnbt::Value::Byte(1),
                )])),
            );
        }
        for tag in components.tags() {
            result.insert(format!("tag:{tag}"), vnbt::Value::Compound(vnbt::Compound::new()));
        }
        result
    }

    fn box_nbt(component: &BoxComponent) -> vnbt::Compound {
        let mut result = vnbt::Compound::new();
        result.insert("enabled".to_string(), vnbt::Value::Byte((!component.is_empty()) as i8));
        result.insert(
            "origin".to_string(),
            vnbt::Value::List(vnbt::List::Float(vec![component.origin_x, component.origin_y, component.origin_z])),
        );
        result.insert(
            "size".to_string(),
            vnbt::Value::List(vnbt::List::Float(vec![component.size_x, component.size_y, component.size_z])),
        );
        result
    }

    fn collision_boxes_nbt(components: &[BoxComponent], protocol_version: i32) -> vnbt::Compound {
        let mut boxes = Vec::new();
        for component in components.iter().filter(|component| !component.is_empty()) {
            // Since 26.60 the client mirrors the box around the middle of the block
            let min_x = if protocol_version >= 2225 {
                8.0 - component.origin_x - component.size_x
            } else {
                8.0 + component.origin_x
            };
            let min_y = component.origin_y;
            let min_z = 8.0 + component.origin_z;
            let mut entry = vnbt::Compound::new();
            entry.insert("minX".to_string(), vnbt::Value::Float(min_x));
            entry.insert("minY".to_string(), vnbt::Value::Float(min_y));
            entry.insert("minZ".to_string(), vnbt::Value::Float(min_z));
            entry.insert("maxX".to_string(), vnbt::Value::Float(min_x + component.size_x));
            entry.insert("maxY".to_string(), vnbt::Value::Float(min_y + component.size_y));
            entry.insert("maxZ".to_string(), vnbt::Value::Float(min_z + component.size_z));
            boxes.push(entry);
        }
        let mut result = vnbt::Compound::new();
        result.insert("enabled".to_string(), vnbt::Value::Byte((!boxes.is_empty()) as i8));
        result.insert("boxes".to_string(), vnbt::Value::List(vnbt::List::Compound(boxes)));
        result
    }

    #[cfg(test)]
    pub(crate) fn populated_stages() -> Vec<Stage> {
        registry().read().populated_stages.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::block::{GeyserCustomBlockComponents, GeyserCustomBlockData};

    #[test]
    fn records_java_stage_order() {
        for stage in
            [Stage::Definition, Stage::NonVanillaRegistration, Stage::VanillaRegistration, Stage::CustomRegistration]
        {
            CustomBlockRegistryPopulator::populate(stage);
        }
        // Another test may populate the registry at the same time, in the same order
        let populated = CustomBlockRegistryPopulator::populated_stages();
        let first = |stage| populated.iter().position(|it| *it == stage).unwrap();
        let order =
            [Stage::Definition, Stage::NonVanillaRegistration, Stage::VanillaRegistration, Stage::CustomRegistration];
        assert!(order.map(first).is_sorted());
    }

    #[test]
    fn block_property_payload_retains_every_collision_box() {
        let components = GeyserCustomBlockComponents::builder()
            .collision_boxes(vec![
                BoxComponent::new(-8.0, 0.0, -8.0, 16.0, 8.0, 16.0),
                BoxComponent::new(-4.0, 8.0, -4.0, 8.0, 8.0, 8.0),
            ])
            .unwrap()
            .build();
        let block =
            GeyserCustomBlockData::builder().name("two_boxes".to_string()).components(components).build().unwrap();
        let payload = CustomBlockRegistryPopulator::block_property_data(block.as_ref(), 7, 2259);
        let boxes = payload
            .get("components")
            .and_then(|value| match value {
                vnbt::Value::Compound(value) => value.get("minecraft:collision_box"),
                _ => None,
            })
            .and_then(|value| match value {
                vnbt::Value::Compound(value) => value.get("boxes"),
                _ => None,
            })
            .and_then(|value| match value {
                vnbt::Value::List(vnbt::List::Compound(value)) => Some(value),
                _ => None,
            })
            .expect("custom block property data must contain collision boxes");
        assert_eq!(boxes.len(), 2);
    }

    #[test]
    fn rotations_are_counted_in_quarters_of_a_full_turn() {
        use geyserite_api::block::custom::component::TransformationComponent;

        let transformation = TransformationComponent::new(-90, 450, 180, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0);
        let components = GeyserCustomBlockComponents::builder().transformation(transformation).unwrap().build();
        let nbt = CustomBlockRegistryPopulator::components_nbt(&components, 2259);
        let Some(vnbt::Value::Compound(nbt)) = nbt.get("minecraft:transformation") else { panic!() };
        assert_eq!(["RX", "RY", "RZ"].map(|axis| nbt[axis].clone()), [3, 1, 2].map(vnbt::Value::Int));
    }

    #[test]
    fn looks_and_interactions_are_sent() {
        use geyserite_api::block::custom::component::{GeometryComponent, MaterialInstance};

        let geometry = GeometryComponent::builder()
            .identifier("geometry.test".to_string())
            .culling(Some("test:rules".to_string()))
            .culling_layer(Some("test:layer".to_string()));
        let builder = || MaterialInstance::builder().ambient_occlusion_exponent(2.5).unwrap();
        let materials = [
            ("north", builder().face_dimming(true).build()),
            ("south", builder().isotropic(true).build()),
            ("east", builder().texture_variation(true).build()),
            ("west", builder().alpha_masked_tint(true).face_dimming(true).build()),
        ];
        let mut components = GeyserCustomBlockComponents::builder().geometry(geometry.build()).interactable(true);
        for (face, material) in materials {
            components = components.material_instance(face.to_string(), material);
        }
        let nbt = CustomBlockRegistryPopulator::components_nbt(&components.build(), 2259);
        let get = |path: &[&str]| {
            let mut value = &nbt[path[0]];
            for name in &path[1..] {
                let vnbt::Value::Compound(compound) = value else { panic!() };
                value = &compound[*name];
            }
            value.clone()
        };
        assert_eq!(get(&["minecraft:geometry", "culling"]), vnbt::Value::String("test:rules".to_string()));
        assert_eq!(get(&["minecraft:geometry", "culling_layer"]), vnbt::Value::String("test:layer".to_string()));
        assert_eq!(get(&["minecraft:custom_components", "hasPlayerInteract"]), vnbt::Value::Byte(1));
        let material = |face, name| get(&["minecraft:material_instances", "materials", face, name]);
        assert_eq!(material("north", "ambient_occlusion"), vnbt::Value::Float(2.5));
        let flags = ["north", "south", "east", "west"].map(|face| material(face, "packed_bools"));
        assert_eq!(flags, [1, 2, 4, 9].map(vnbt::Value::Byte));
    }

    #[test]
    fn collision_boxes_are_mirrored_since_26_60() {
        let quarter = [BoxComponent::new(-8.0, 0.0, -8.0, 4.0, 16.0, 16.0)];
        let sides = |protocol| {
            let boxes = CustomBlockRegistryPopulator::collision_boxes_nbt(&quarter, protocol);
            let Some(vnbt::Value::List(vnbt::List::Compound(boxes))) = boxes.get("boxes") else { panic!() };
            (boxes[0]["minX"].clone(), boxes[0]["maxX"].clone())
        };
        assert_eq!(sides(2193), (vnbt::Value::Float(0.0), vnbt::Value::Float(4.0)));
        assert_eq!(sides(2225), (vnbt::Value::Float(12.0), vnbt::Value::Float(16.0)));
    }
}
