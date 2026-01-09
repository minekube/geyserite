//! Enchantment component types
//!
//! Ported from: org/geysermc/geyser/item/enchantment/EnchantmentComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/enchantment/EnchantmentComponent.java

/// Enchantment components that modify item behavior
///
/// Ported from: org/geysermc/geyser/item/enchantment/EnchantmentComponent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/enchantment/EnchantmentComponent.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EnchantmentComponent {
    /// Prevents armor from being changed while equipped
    PreventArmorChange,
}

impl EnchantmentComponent {
    /// Singleton constant for prevent armor change
    pub const PREVENT_ARMOR_CHANGE: EnchantmentComponent = EnchantmentComponent::PreventArmorChange;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_enchantment_component() {
        let component = EnchantmentComponent::PREVENT_ARMOR_CHANGE;
        assert_eq!(component, EnchantmentComponent::PreventArmorChange);
    }
}
