//! Enchantment data for items
//!
//! Ported from: org/geysermc/geyser/item/enchantment/Enchantment.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/enchantment/Enchantment.java

// TODO: Port BedrockEnchantment from inventory/item/bedrock_enchantment
// use crate::inventory::item::bedrock_enchantment::BedrockEnchantment;
use crate::item::enchantment_component::EnchantmentComponent;
use crate::item::Item;  // Fixed: use re-exported Item from item module
use crate::session::cache::registry::RegistryEntryContext;
use crate::session::cache::tags::GeyserHolderSet;
// TODO: nbtx::NbtTag doesn't exist - check correct type from nbtx crate
// use nbtx::NbtTag;
use std::collections::HashSet;

/// Enchantment data
///
/// Contains all properties of an enchantment including effects, supported items,
/// level constraints, and Bedrock mapping.
#[derive(Debug, Clone)]
pub struct Enchantment {
    /// Set of components that modify enchantment behavior
    pub effects: HashSet<EnchantmentComponent>,

    /// Items this enchantment can be applied to
    pub supported_items: GeyserHolderSet<Item>,

    /// Maximum level for this enchantment
    pub max_level: i32,

    /// Description text (only populated if bedrock_enchantment is None)
    pub description: Option<String>,

    /// Anvil cost (also used as rarity multiplier)
    pub anvil_cost: i32,

    /// Set of enchantments that are mutually exclusive with this one
    pub exclusive_set: GeyserHolderSet<Enchantment>,

    /// Corresponding Bedrock enchantment, if any
    /// TODO: Use BedrockEnchantment when inventory/item/bedrock_enchantment is ported
    pub bedrock_enchantment: Option<()>,  // Stub until BedrockEnchantment is ported
}

impl Enchantment {
    /// Reads enchantment data from registry entry context
    ///
    /// # Arguments
    /// * `context` - Registry entry context containing NBT data
    ///
    /// # Returns
    /// The parsed enchantment
    pub fn read(_context: &RegistryEntryContext) -> Self {
        // TODO: Blocked on nbtx::NbtTag - need to determine correct NBT type from nbtx crate
        todo!("Enchantment::read requires nbtx NBT types");
        /*
        let data = context.data();

        // Read enchantment effects/components
        let effects = if let Some(NbtTag::Compound(effects_compound)) = data.get("effects") {
            Self::read_enchantment_components(effects_compound)
        } else {
            HashSet::new()
        };

        // Read supported items
        let supported_items = if let Some(session) = context.session() {
            if let Some(supported_items_tag) = data.get("supported_items") {
                GeyserHolderSet::read_holder_set(session, JavaRegistries::ITEM, supported_items_tag)
            } else {
                GeyserHolderSet::empty(JavaRegistries::ITEM)
            }
        } else {
            GeyserHolderSet::empty(JavaRegistries::ITEM)
        };

        // Read max level
        let max_level = data.get("max_level")
            .and_then(|tag| {
                if let NbtTag::Int(val) = tag {
                    Some(*val)
                } else {
                    None
                }
            })
            .unwrap_or(1);

        // Read anvil cost
        let anvil_cost = data.get("anvil_cost")
            .and_then(|tag| {
                if let NbtTag::Int(val) = tag {
                    Some(*val)
                } else {
                    None
                }
            })
            .unwrap_or(0);

        // Read exclusive set
        let exclusive_set = if let Some(exclusive_set_tag) = data.get("exclusive_set") {
            GeyserHolderSet::read_holder_set_with_mapper(
                JavaRegistries::ENCHANTMENT,
                exclusive_set_tag,
                |_id| context.network_id(),
            )
        } else {
            GeyserHolderSet::empty(JavaRegistries::ENCHANTMENT)
        };

        // Get Bedrock enchantment mapping
        let bedrock_enchantment = BedrockEnchantment::get_by_java_identifier(&context.id().to_string());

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
        */
    }

    /// Reads enchantment components from NBT compound
    ///
    /// # Arguments
    /// * `effects` - NBT compound containing effect data
    ///
    /// # Returns
    /// Set of enchantment components
    #[allow(dead_code)]
    fn read_enchantment_components(_effects: &()) -> HashSet<EnchantmentComponent> {
        // TODO: Blocked on nbtx::CompoundTag
        todo!("read_enchantment_components requires nbtx::CompoundTag");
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
    /// TODO: Return Option<BedrockEnchantment> when inventory/item/bedrock_enchantment is ported
    pub fn bedrock_enchantment(&self) -> Option<()> {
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
    pub fn supported_items(&self) -> &GeyserHolderSet<Item> {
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
    fn test_read_enchantment_components() {
        let mut compound = crate::translator::protocol::java::MetadataType::new();
        compound.insert("minecraft:prevent_armor_change".to_string(), NbtTag::Byte(1));

        let components = Enchantment::read_enchantment_components(&compound);
        assert_eq!(components.len(), 1);
        assert!(components.contains(&EnchantmentComponent::PreventArmorChange));
    }

    #[test]
    fn test_read_empty_components() {
        let compound = crate::translator::protocol::java::MetadataType::new();
        let components = Enchantment::read_enchantment_components(&compound);
        assert!(components.is_empty());
    }
}
