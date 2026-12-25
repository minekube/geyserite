//! What the predicates of custom items can ask about an item
//!
//! Ported from: org/geysermc/geyser/item/custom/GeyserItemPredicateContext.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/custom/GeyserItemPredicateContext.java

use geyserite_api::{ChargeType, ChargedProjectile, Identifier, ItemPredicateContext, MinecraftPredicateContext};
use geyserite_protocol_java::data::component::{DataComponentType, DataComponents, TrimMaterialHolder};

use crate::{inventory::GeyserItemStack, session::GeyserSession, util::fraction::Fraction};

/// Live view of a Java stack for v2 custom-item predicates.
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
        DataComponentType::SwingAnimation => "minecraft:swing_animation",
        _ => return None,
    };
    Identifier::parse(identifier).ok()
}
