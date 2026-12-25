//! Custom item translator
//!
//! Ported from: org/geysermc/geyser/translator/item/CustomItemTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/item/CustomItemTranslator.java
//!
use std::sync::Arc;
use geyserite_api::{ChargeType, ChargedProjectile, CustomItemDefinition, Identifier, ItemPredicateContext, MinecraftPredicateContext, PredicateStrategy};
use geyserite_api::util::TriState;
use geyserite_protocol_java::data::component::{CustomModelData, DataComponentType, DataComponents, TrimMaterialHolder};

use crate::{inventory::GeyserItemStack, session::GeyserSession, util::fraction::Fraction};

/// Custom item translator for mapping data components to custom item definitions
///
/// This is only a separate module for testing purposes so we don't have to load
/// in GeyserImpl in ItemTranslator.
pub struct CustomItemTranslator;

/// Live view of a Java stack for v2 custom-item predicates.
///
/// Ported from: org/geysermc/geyser/item/custom/GeyserItemPredicateContext.java
pub struct GeyserItemPredicateContext<'a> {
    components: &'a DataComponents,
    count: i32,
    dimension: Identifier,
    component_identifiers: Vec<Identifier>,
    charged_projectiles: Vec<ChargedProjectile>,
    fishing_rod_cast: bool,
    bundle_fullness: f32,
    trim_material: Option<Identifier>,
}

impl<'a> GeyserItemPredicateContext<'a> {
    /// Creates the memoized runtime view Java builds from the session, gathered stack
    /// components, and stack amount. All context values are snapshotted so predicates in one
    /// definition pass see the same state as the subsequent definitions.
    pub fn new(session: &GeyserSession, components: &'a DataComponents, count: i32, dimension: Identifier) -> Self {
        let component_identifiers = components.component_types().filter_map(component_identifier).collect();
        let charged_projectiles = components.get_item_stack_list(DataComponentType::ChargedProjectiles)
            .unwrap_or_default().iter().filter_map(|stack| {
                ChargedProjectile::new(
                    if session.item_mappings().get_mapping(stack.item_id).is_some_and(|mapping| mapping.java_identifier == "minecraft:firework_rocket") { ChargeType::Rocket } else { ChargeType::Arrow },
                    u32::try_from(stack.count).ok()?.max(1),
                ).ok()
            }).collect();
        let bundle_fullness = components.get_item_stack_list(DataComponentType::BundleContents)
            .map_or(0.0, |stacks| bundle_weight(session, stacks).to_f32());
        let trim_material = components.get_trim().and_then(|trim| match &trim.material {
            TrimMaterialHolder::RegistryId(id) => session.registry_cache().read().trim_material_by_id(*id)
                .and_then(|material| Identifier::parse(&if material.id.contains(':') { material.id.clone() } else { format!("minecraft:{}", material.id) }).ok()),
            TrimMaterialHolder::Custom(_) => None,
        });
        Self { components, count, dimension, component_identifiers, charged_projectiles, fishing_rod_cast: session.has_fishing_rod_cast(), bundle_fullness, trim_material }
    }
}

impl MinecraftPredicateContext for GeyserItemPredicateContext<'_> {
    fn dimension(&self) -> &Identifier { &self.dimension }
}

impl ItemPredicateContext for GeyserItemPredicateContext<'_> {
    fn count(&self) -> i32 { self.count }
    fn max_stack_size(&self) -> i32 { self.components.get_int(DataComponentType::MaxStackSize).unwrap_or(64) }
    fn damage(&self) -> i32 { self.components.get_int(DataComponentType::Damage).unwrap_or(0) }
    fn max_damage(&self) -> i32 { self.components.get_int(DataComponentType::MaxDamage).unwrap_or(0) }
    fn has_fishing_rod_cast(&self) -> bool { self.fishing_rod_cast }
    fn unbreakable(&self) -> bool { self.components.contains(DataComponentType::Unbreakable) }
    fn bundle_fullness(&self) -> f32 { self.bundle_fullness }
    fn trim_material(&self) -> Option<&Identifier> { self.trim_material.as_ref() }
    fn charged_projectiles(&self) -> &[ChargedProjectile] { &self.charged_projectiles }
    fn components(&self) -> &[Identifier] { &self.component_identifiers }
    fn custom_model_data_flag(&self, index: usize) -> bool { self.components.get_custom_model_data().and_then(|value| value.bools.get(index)).copied().unwrap_or(false) }
    fn custom_model_data_string(&self, index: usize) -> Option<&str> { self.components.get_custom_model_data().and_then(|value| value.strings.get(index)).map(String::as_str) }
    fn custom_model_data_float(&self, index: usize) -> f32 { self.components.get_custom_model_data().and_then(|value| value.floats.get(index)).copied().unwrap_or(0.0) }
}

/// Java's `BundleInventoryTranslator.calculateBundleWeight`, applied directly to the protocol
/// templates stored in `BUNDLE_CONTENTS`. It retains nested bundle weights and per-item default
/// component resolution instead of collapsing the wire list to a count.
fn bundle_weight(session: &GeyserSession, stacks: &[geyserite_protocol_java::data::component::ItemStackTemplate]) -> Fraction {
    stacks.iter().fold(Fraction::ZERO, |weight, stack| {
        let nested = stack.data_components.get_item_stack_list(DataComponentType::BundleContents)
            .map(|contents| Fraction::new(1, 16) + bundle_weight(session, contents));
        let per_item = nested.unwrap_or_else(|| {
            let max_stack_size = session.item_mappings().get_mapping(stack.item_id).map_or(64, |mapping| {
                GeyserItemStack::with_data_components(stack.item_id, stack.count, stack.data_components.clone())
                    .gather_components(&mapping.java_identifier, &session.component_cache().read())
                    .get_int(DataComponentType::MaxStackSize)
                    .unwrap_or(64)
            });
            Fraction::new(1, max_stack_size)
        });
        weight + per_item * Fraction::new(stack.count, 1)
    })
}

fn component_identifier(component: DataComponentType) -> Option<Identifier> {
    let identifier = match component {
        DataComponentType::MaxStackSize => "minecraft:max_stack_size",
        DataComponentType::MaxDamage => "minecraft:max_damage",
        DataComponentType::Damage => "minecraft:damage",
        DataComponentType::Unbreakable => "minecraft:unbreakable",
        DataComponentType::ItemModel => "minecraft:item_model",
        DataComponentType::CustomModelData => "minecraft:custom_model_data",
        DataComponentType::Trim => "minecraft:trim",
        DataComponentType::ChargedProjectiles => "minecraft:charged_projectiles",
        DataComponentType::BundleContents => "minecraft:bundle_contents",
        DataComponentType::Repairable => "minecraft:repairable",
        DataComponentType::PiercingWeapon => "minecraft:piercing_weapon",
        DataComponentType::KineticWeapon => "minecraft:kinetic_weapon",
        DataComponentType::AttackAnimation => "minecraft:attack_animation",
        _ => return None,
    };
    Identifier::parse(identifier).ok()
}

impl CustomItemTranslator {
    /// Selects a v2 definition using Java's priority and predicate strategy.
    /// Definitions with equal priority are tried from the most specific
    /// predicate list to the least specific, matching the registration order
    /// used by `CustomItemRegistryPopulator`.
    pub fn get_custom_item_v2(
        definitions: &[Arc<dyn CustomItemDefinition>],
        context: &dyn ItemPredicateContext,
    ) -> Option<Arc<dyn CustomItemDefinition>> {
        let mut definitions = definitions.to_vec();
        definitions.sort_by(|left, right| {
            right.priority().cmp(&left.priority()).then_with(|| {
                right.predicates().len().cmp(&left.predicates().len())
            })
        });
        definitions.into_iter().find(|definition| match definition.predicate_strategy() {
            PredicateStrategy::And => definition
                .predicates()
                .iter()
                .all(|predicate| predicate.test(context)),
            PredicateStrategy::Or => definition
                .predicates()
                .iter()
                .any(|predicate| predicate.test(context)),
        })
    }

    /// Gets the custom item definition for the given data components and item mapping
    ///
    /// This function implements Minecraft's predicate system which works exclusively on
    /// comparing float numbers. A value doesn't necessarily have to match 100%; it just
    /// has to be the first to meet all predicate conditions.
    ///
    /// The order of iteration is important as the first to match will be the chosen display item.
    /// For example, if CustomModelData is set to 2f as the requirement, then the NBT can be
    /// any number greater or equal (2, 3, 4...).
    ///
    /// # Arguments
    /// * `components` - The data components from the Java item
    /// * `mapping` - The item mapping containing custom item options
    ///
    /// # Returns
    /// The custom item definition if a match is found, None otherwise
    pub fn get_custom_item(
        components: Option<&DataComponents>,
        mapping: &ItemMappingWithCustom,
    ) -> Option<ItemDefinition> {
        let components = components?;
        let custom_mappings = &mapping.custom_item_options;

        if custom_mappings.is_empty() {
            return None;
        }

        // Extract custom model data
        let mut custom_model_data_float = 0.0f32;
        if let Some(custom_model_data) = get_custom_model_data(components) {
            if !custom_model_data.floats.is_empty() {
                custom_model_data_float = custom_model_data.floats[0];
            }
        }

        // Check if item can be damaged
        let check_damage = mapping.default_max_damage > 0;
        let damage = if !check_damage {
            0
        } else {
            get_damage(components).unwrap_or(0)
        };
        let unbreakable = check_damage && !Self::is_damaged(components, damage);

        // Iterate through custom mappings to find a match
        for (options, definition) in custom_mappings {
            // Code note: there may be two or more conditions that a custom item must follow,
            // hence the "continues" here with the return at the end.

            // Implementation details: Java's predicate system works exclusively on comparing
            // float numbers. A value doesn't necessarily have to match 100%; it just has to
            // be the first to meet all predicate conditions. This is also why the order of
            // iteration is important as the first to match will be the chosen display item.

            if check_damage {
                if unbreakable && options.unbreakable == TriState::False {
                    continue;
                }

                if let Some(damage_predicate) = options.damage_predicate {
                    if damage < damage_predicate {
                        continue;
                    }
                }
            } else {
                if options.unbreakable != TriState::NotSet || options.damage_predicate.is_some() {
                    // These will never match on this item. 1.19.2 behavior
                    // Maybe move this to CustomItemRegistryPopulator since it'll be the same for every item?
                    continue;
                }
            }

            if let Some(custom_model_data_option) = options.custom_model_data {
                if custom_model_data_float < custom_model_data_option as f32 {
                    continue;
                }
            }

            if options.default_item {
                return None;
            }

            return Some(definition.clone());
        }

        None
    }

    /// Checks if an item is damaged
    ///
    /// Based on Mojmap equivalent from 1.19.2
    ///
    /// # Arguments
    /// * `components` - The data components
    /// * `damage` - The damage value
    ///
    /// # Returns
    /// true if the item is damaged
    fn is_damaged(components: &DataComponents, damage: i32) -> bool {
        Self::is_damagable_item(components) && damage > 0
    }

    /// Checks if an item can be damaged
    ///
    /// Based on Mojmap equivalent from 1.19.2
    ///
    /// # Arguments
    /// * `components` - The data components
    ///
    /// # Returns
    /// true if the item can be damaged
    fn is_damagable_item(components: &DataComponents) -> bool {
        // mapping.getMaxDamage > 0 should also be checked (return false if not true)
        // but we already check prior to this function
        !components.contains(DataComponentType::Unbreakable)
    }
}

// ============================================================================
// Helper Functions for DataComponents Access
// ============================================================================

/// Gets the fully decoded MCProtocolLib custom-model-data payload.
///
fn get_custom_model_data(components: &DataComponents) -> Option<&CustomModelData> {
    components.get_custom_model_data()
}

/// Get damage value from data components
fn get_damage(components: &DataComponents) -> Option<i32> {
    components.get_int(DataComponentType::Damage)
}

// ============================================================================
// Types for Custom Item System
// ============================================================================

/// Custom model data component value
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/item/component/CustomModelData.java
/// Item definition from Bedrock protocol
///
/// This represents a Bedrock item that should be displayed when all
/// predicate conditions are met.
#[derive(Debug, Clone)]
pub struct ItemDefinition {
    /// The runtime ID for this item on Bedrock
    pub runtime_id: i32,
    /// The identifier for this item
    pub identifier: String,
    /// Whether this is a component-based item
    pub component_based: bool,
}

/// Extended item mapping that includes custom item options
///
/// This extends the basic ItemMapping with custom item support.
#[derive(Debug, Clone)]
pub struct ItemMappingWithCustom {
    /// Java item ID
    pub java_id: i32,
    /// Bedrock runtime ID
    pub bedrock_runtime_id: i32,
    /// Bedrock item identifier
    pub bedrock_identifier: String,
    /// Java item identifier
    pub java_identifier: String,
    /// Stack size
    pub stack_size: i32,
    /// Whether this is a block item
    pub is_block: bool,
    /// Default max damage for this item (0 for non-damageable items)
    pub default_max_damage: i32,
    /// Custom item option mappings
    pub custom_item_options: Vec<(CustomItemOptions, ItemDefinition)>,
}

/// Custom item options for predicate matching
///
/// Ported from: org/geysermc/geyser/api/item/custom/CustomItemOptions.java
#[derive(Debug, Clone)]
pub struct CustomItemOptions {
    /// Unbreakable state requirement
    pub unbreakable: TriState,
    /// Minimum damage predicate
    pub damage_predicate: Option<i32>,
    /// Custom model data predicate
    pub custom_model_data: Option<i32>,
    /// Whether this represents the default item display
    pub default_item: bool,
}

impl Default for CustomItemOptions {
    fn default() -> Self {
        Self {
            unbreakable: TriState::NotSet,
            damage_predicate: None,
            custom_model_data: None,
            default_item: false,
        }
    }
}

impl CustomItemOptions {
    /// Create new custom item options
    pub fn new() -> Self {
        Self::default()
    }

    /// Set unbreakable requirement
    pub fn with_unbreakable(mut self, state: TriState) -> Self {
        self.unbreakable = state;
        self
    }

    /// Set damage predicate
    pub fn with_damage_predicate(mut self, damage: i32) -> Self {
        self.damage_predicate = Some(damage);
        self
    }

    /// Set custom model data predicate
    pub fn with_custom_model_data(mut self, cmd: i32) -> Self {
        self.custom_model_data = Some(cmd);
        self
    }

    /// Set as default item
    pub fn with_default_item(mut self, default: bool) -> Self {
        self.default_item = default;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_mapping(max_damage: i32, options: Vec<(CustomItemOptions, ItemDefinition)>) -> ItemMappingWithCustom {
        ItemMappingWithCustom {
            java_id: 1,
            bedrock_runtime_id: 1,
            bedrock_identifier: "test:item".to_string(),
            java_identifier: "minecraft:test_item".to_string(),
            stack_size: 64,
            is_block: false,
            default_max_damage: max_damage,
            custom_item_options: options,
        }
    }

    fn make_definition(runtime_id: i32) -> ItemDefinition {
        ItemDefinition {
            runtime_id,
            identifier: format!("custom:item_{}", runtime_id),
            component_based: false,
        }
    }

    #[test]
    fn test_no_components_returns_none() {
        let mapping = make_mapping(0, vec![(
            CustomItemOptions::new(),
            make_definition(100),
        )]);

        let result = CustomItemTranslator::get_custom_item(None, &mapping);
        assert!(result.is_none());
    }

    #[test]
    fn test_empty_options_returns_none() {
        let components = DataComponents::new();
        let mapping = make_mapping(0, vec![]);

        let result = CustomItemTranslator::get_custom_item(Some(&components), &mapping);
        assert!(result.is_none());
    }

    #[test]
    fn test_default_item_returns_none() {
        let components = DataComponents::new();
        let mapping = make_mapping(0, vec![(
            CustomItemOptions::new().with_default_item(true),
            make_definition(100),
        )]);

        let result = CustomItemTranslator::get_custom_item(Some(&components), &mapping);
        assert!(result.is_none());
    }

    #[test]
    fn test_basic_match() {
        let components = DataComponents::new();
        let mapping = make_mapping(0, vec![(
            CustomItemOptions::new(),
            make_definition(100),
        )]);

        let result = CustomItemTranslator::get_custom_item(Some(&components), &mapping);
        assert!(result.is_some());
        assert_eq!(result.unwrap().runtime_id, 100);
    }

    #[test]
    fn test_damage_predicate_check_on_non_damageable() {
        // If item can't take damage (max_damage = 0), damage predicates should never match
        let components = DataComponents::new();
        let mapping = make_mapping(0, vec![(
            CustomItemOptions::new().with_damage_predicate(10),
            make_definition(100),
        )]);

        let result = CustomItemTranslator::get_custom_item(Some(&components), &mapping);
        assert!(result.is_none());
    }

    #[test]
    fn test_unbreakable_false_on_non_damageable() {
        // unbreakable != NOT_SET should not match on non-damageable items
        let components = DataComponents::new();
        let mapping = make_mapping(0, vec![(
            CustomItemOptions::new().with_unbreakable(TriState::False),
            make_definition(100),
        )]);

        let result = CustomItemTranslator::get_custom_item(Some(&components), &mapping);
        assert!(result.is_none());
    }

    #[test]
    fn test_first_match_wins() {
        let components = DataComponents::new();
        let mapping = make_mapping(0, vec![
            (CustomItemOptions::new(), make_definition(100)),
            (CustomItemOptions::new(), make_definition(200)),
        ]);

        let result = CustomItemTranslator::get_custom_item(Some(&components), &mapping);
        assert!(result.is_some());
        assert_eq!(result.unwrap().runtime_id, 100);
    }
}
