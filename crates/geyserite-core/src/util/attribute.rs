//! Attribute utilities for calculating attribute values with modifiers
//!
//! Ported from: org/geysermc/geyser/util/AttributeUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/AttributeUtils.java
//!
//! Provides functions for calculating attribute values with modifiers applied.

/// Modifier operation types that determine how a modifier affects the attribute value
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModifierOperation {
    /// Adds the modifier amount directly to the base value
    Add,
    /// Adds (base * amount) to the current value
    AddMultipliedBase,
    /// Multiplies the current value by (1 + amount)
    AddMultipliedTotal,
}

/// A single attribute modifier
#[derive(Debug, Clone)]
pub struct AttributeModifier {
    /// The amount this modifier contributes
    pub amount: f64,
    /// How this modifier is applied
    pub operation: ModifierOperation,
}

impl AttributeModifier {
    /// Create a new attribute modifier
    pub fn new(amount: f64, operation: ModifierOperation) -> Self {
        Self { amount, operation }
    }
}

/// An attribute with a base value and list of modifiers
#[derive(Debug, Clone)]
pub struct Attribute {
    /// The base value before modifiers
    pub value: f64,
    /// List of modifiers to apply
    pub modifiers: Vec<AttributeModifier>,
}

impl Attribute {
    /// Create a new attribute with a base value
    pub fn new(value: f64) -> Self {
        Self {
            value,
            modifiers: Vec::new(),
        }
    }

    /// Add a modifier to this attribute
    pub fn with_modifier(mut self, modifier: AttributeModifier) -> Self {
        self.modifiers.push(modifier);
        self
    }
}

/// Calculate the final attribute value with all modifiers applied.
///
/// The calculation follows Minecraft's attribute modifier system:
/// 1. First, all ADD modifiers are applied to get the base value
/// 2. Then, all ADD_MULTIPLIED_BASE modifiers add (base * amount) to the value
/// 3. Finally, all ADD_MULTIPLIED_TOTAL modifiers multiply value by (1 + amount)
///
/// See: <https://minecraft.wiki/w/Attribute#Modifiers>
///
/// # Arguments
/// * `attribute` - The attribute to calculate
///
/// # Returns
/// The final attribute value with all modifiers applied
pub fn calculate_value(attribute: &Attribute) -> f64 {
    // Step 1: Apply ADD modifiers to get base
    let mut base = attribute.value;
    for modifier in &attribute.modifiers {
        if modifier.operation == ModifierOperation::Add {
            base += modifier.amount;
        }
    }

    // Step 2: Apply ADD_MULTIPLIED_BASE modifiers
    let mut value = base;
    for modifier in &attribute.modifiers {
        if modifier.operation == ModifierOperation::AddMultipliedBase {
            value += base * modifier.amount;
        }
    }

    // Step 3: Apply ADD_MULTIPLIED_TOTAL modifiers
    for modifier in &attribute.modifiers {
        if modifier.operation == ModifierOperation::AddMultipliedTotal {
            value *= 1.0 + modifier.amount;
        }
    }

    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_no_modifiers() {
        let attr = Attribute::new(10.0);
        assert!((calculate_value(&attr) - 10.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_add_modifier() {
        let attr = Attribute::new(10.0)
            .with_modifier(AttributeModifier::new(5.0, ModifierOperation::Add));
        assert!((calculate_value(&attr) - 15.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_multiply_base_modifier() {
        let attr = Attribute::new(10.0)
            .with_modifier(AttributeModifier::new(0.5, ModifierOperation::AddMultipliedBase));
        // base=10, value = 10 + (10 * 0.5) = 15
        assert!((calculate_value(&attr) - 15.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_multiply_total_modifier() {
        let attr = Attribute::new(10.0)
            .with_modifier(AttributeModifier::new(0.5, ModifierOperation::AddMultipliedTotal));
        // value = 10 * 1.5 = 15
        assert!((calculate_value(&attr) - 15.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_combined_modifiers() {
        let attr = Attribute::new(10.0)
            .with_modifier(AttributeModifier::new(5.0, ModifierOperation::Add))
            .with_modifier(AttributeModifier::new(0.2, ModifierOperation::AddMultipliedBase))
            .with_modifier(AttributeModifier::new(0.1, ModifierOperation::AddMultipliedTotal));
        
        // base = 10 + 5 = 15
        // value = 15 + (15 * 0.2) = 15 + 3 = 18
        // value = 18 * 1.1 = 19.8
        assert!((calculate_value(&attr) - 19.8).abs() < f64::EPSILON);
    }

    #[test]
    fn test_multiple_add_modifiers() {
        let attr = Attribute::new(10.0)
            .with_modifier(AttributeModifier::new(2.0, ModifierOperation::Add))
            .with_modifier(AttributeModifier::new(3.0, ModifierOperation::Add));
        assert!((calculate_value(&attr) - 15.0).abs() < f64::EPSILON);
    }
}
