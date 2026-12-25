//! Enchantment data for items
//!
//! Ported from: org/geysermc/geyser/item/enchantment/Enchantment.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/enchantment/Enchantment.java

use crate::inventory::BedrockEnchantment;
use crate::item::enchantment_component::EnchantmentComponent;
use crate::registry::ItemMapping;
use crate::session::cache::registry::{JavaRegistryKey, RegistryEntryContext};
use crate::session::cache::tags::GeyserHolderSet;
use nbtx::Value as NbtValue;
use std::collections::{HashMap, HashSet};

/// Enchantment data
///
/// Contains all properties of an enchantment including effects, supported items,
/// level constraints, and Bedrock mapping.
///
/// The `description` field is only populated if `bedrock_enchantment` is None.
/// The `anvil_cost` field also serves as a rarity multiplier.
#[derive(Debug, Clone)]
pub struct Enchantment {
    /// Set of components that modify enchantment behavior
    pub effects: HashSet<EnchantmentComponent>,

    /// Items this enchantment can be applied to
    pub supported_items: GeyserHolderSet<ItemMapping>,

    /// Maximum level for this enchantment
    pub max_level: i32,

    /// Description text (only populated if bedrock_enchantment is None)
    pub description: Option<String>,

    /// Anvil cost (also used as rarity multiplier)
    pub anvil_cost: i32,

    /// Set of enchantments that are mutually exclusive with this one
    pub exclusive_set: GeyserHolderSet<Enchantment>,

    /// Corresponding Bedrock enchantment, if any
    pub bedrock_enchantment: Option<BedrockEnchantment>,
}

impl Enchantment {
    /// Reads enchantment data from registry entry context
    ///
    /// # Arguments
    /// * `context` - Registry entry context containing NBT data
    /// * `item_registry` - The registry key for items
    /// * `enchantment_registry` - The registry key for enchantments
    ///
    /// # Returns
    /// The parsed enchantment
    pub fn read(
        context: &RegistryEntryContext,
        item_registry: JavaRegistryKey<ItemMapping>,
        enchantment_registry: JavaRegistryKey<Enchantment>,
    ) -> Self {
        let data = context.data();

        // Read enchantment effects/components from the "effects" compound
        let effects = if let NbtValue::Compound(compound) = data {
            if let Some(NbtValue::Compound(effects_compound)) = compound.get("effects") {
                Self::read_enchantment_components(effects_compound)
            } else {
                HashSet::new()
            }
        } else {
            HashSet::new()
        };

        // Read supported items using GeyserHolderSet
        let supported_items = if let NbtValue::Compound(compound) = data {
            let supported_items_tag = compound.get("supported_items");
            GeyserHolderSet::read_holder_set(
                item_registry,
                supported_items_tag,
                |key| context.get_network_id(key),
            )
        } else {
            GeyserHolderSet::empty(item_registry)
        };

        // Read max level (default 1)
        let max_level = if let NbtValue::Compound(compound) = data {
            Self::get_int(compound, "max_level").unwrap_or(1)
        } else {
            1
        };

        // Read anvil cost (default 0)
        let anvil_cost = if let NbtValue::Compound(compound) = data {
            Self::get_int(compound, "anvil_cost").unwrap_or(0)
        } else {
            0
        };

        // Read exclusive set of mutually exclusive enchantments
        let exclusive_set = if let NbtValue::Compound(compound) = data {
            let exclusive_set_tag = compound.get("exclusive_set");
            GeyserHolderSet::read_holder_set(
                enchantment_registry,
                exclusive_set_tag,
                |key| context.get_network_id(key),
            )
        } else {
            GeyserHolderSet::empty(enchantment_registry)
        };

        // Get Bedrock enchantment mapping by Java identifier
        let bedrock_enchantment = BedrockEnchantment::from_java_identifier(context.id());

        // Only need description if there's no Bedrock enchantment
        let description = if bedrock_enchantment.is_none() {
            Some(context.deserialize_description())
        } else {
            None
        };

        Self {
            effects,
            supported_items,
            max_level,
            description,
            anvil_cost,
            exclusive_set,
            bedrock_enchantment,
        }
    }

    /// Reads enchantment components from NBT compound
    ///
    /// Currently only recognizes "minecraft:prevent_armor_change".
    /// Additional components can be added as needed.
    ///
    /// # Arguments
    /// * `effects` - NBT compound containing effect data
    ///
    /// # Returns
    /// Set of enchantment components
    fn read_enchantment_components(effects: &HashMap<String, NbtValue>) -> HashSet<EnchantmentComponent> {
        let mut components = HashSet::new();
        for key in effects.keys() {
            match key.as_str() {
                "minecraft:prevent_armor_change" => {
                    components.insert(EnchantmentComponent::PreventArmorChange);
                }
                // Additional components can be added here as the Java implementation expands
                _ => {}
            }
        }
        components
    }

    /// Helper to extract an integer from an NBT compound
    fn get_int(compound: &HashMap<String, NbtValue>, key: &str) -> Option<i32> {
        match compound.get(key)? {
            NbtValue::Int(v) => Some(*v),
            NbtValue::Long(v) => Some(*v as i32),
            NbtValue::Short(v) => Some(*v as i32),
            NbtValue::Byte(v) => Some(*v as i32),
            _ => None,
        }
    }

    /// Gets the maximum level for this enchantment
    pub fn max_level(&self) -> i32 {
        self.max_level
    }

    /// Gets the anvil cost (also used as rarity multiplier)
    pub fn anvil_cost(&self) -> i32 {
        self.anvil_cost
    }

    /// Gets the Bedrock enchantment mapping, if any
    pub fn bedrock_enchantment(&self) -> Option<BedrockEnchantment> {
        self.bedrock_enchantment
    }

    /// Gets the description text (only present if no Bedrock mapping exists)
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    /// Gets the set of enchantment components
    pub fn effects(&self) -> &HashSet<EnchantmentComponent> {
        &self.effects
    }

    /// Gets the supported items holder set
    pub fn supported_items(&self) -> &GeyserHolderSet<ItemMapping> {
        &self.supported_items
    }

    /// Gets the exclusive set of mutually exclusive enchantments
    pub fn exclusive_set(&self) -> &GeyserHolderSet<Enchantment> {
        &self.exclusive_set
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_enchantment_component_variants() {
        let component = EnchantmentComponent::PreventArmorChange;
        assert_eq!(component, EnchantmentComponent::PreventArmorChange);
    }

    #[test]
    fn test_read_enchantment_components_empty() {
        let effects = HashMap::new();
        let components = Enchantment::read_enchantment_components(&effects);
        assert!(components.is_empty());
    }

    #[test]
    fn test_read_enchantment_components_prevent_armor_change() {
        let mut effects = HashMap::new();
        effects.insert("minecraft:prevent_armor_change".to_string(), NbtValue::Compound(HashMap::new()));
        let components = Enchantment::read_enchantment_components(&effects);
        assert_eq!(components.len(), 1);
        assert!(components.contains(&EnchantmentComponent::PreventArmorChange));
    }

    #[test]
    fn test_get_int() {
        let mut compound = HashMap::new();
        compound.insert("int_val".to_string(), NbtValue::Int(42));
        compound.insert("long_val".to_string(), NbtValue::Long(100));
        compound.insert("short_val".to_string(), NbtValue::Short(10));
        compound.insert("byte_val".to_string(), NbtValue::Byte(5));
        compound.insert("string_val".to_string(), NbtValue::String("not a number".to_string()));

        assert_eq!(Enchantment::get_int(&compound, "int_val"), Some(42));
        assert_eq!(Enchantment::get_int(&compound, "long_val"), Some(100));
        assert_eq!(Enchantment::get_int(&compound, "short_val"), Some(10));
        assert_eq!(Enchantment::get_int(&compound, "byte_val"), Some(5));
        assert_eq!(Enchantment::get_int(&compound, "string_val"), None);
        assert_eq!(Enchantment::get_int(&compound, "missing"), None);
    }
}
