//! Bedrock item NBT builder
//!
//! Ported from: org/geysermc/geyser/translator/item/BedrockItemBuilder.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/item/BedrockItemBuilder.java
//!
//! An intermediary class for building Bedrock item NBT data,
//! with easy access to lore and display properties.

use std::collections::HashMap;

/// Builder for Bedrock item NBT
///
/// Provides convenient methods for constructing item NBT data
/// with display name, lore, enchantments, and other properties.
#[derive(Debug, Clone, Default)]
pub struct BedrockItemBuilder {
    /// Custom display name
    custom_name: Option<String>,
    /// Lore lines
    lore: Option<Vec<String>>,
    /// Damage value
    damage: Option<i32>,
    /// Additional NBT fields
    nbt: HashMap<String, NbtBuilderValue>,
}

/// NBT values for the builder
#[derive(Debug, Clone)]
pub enum NbtBuilderValue {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    String(String),
    List(Vec<NbtBuilderValue>),
    Compound(HashMap<String, NbtBuilderValue>),
}

impl BedrockItemBuilder {
    /// Create a new builder
    pub fn new() -> Self {
        Self::default()
    }

    /// Get the custom name
    pub fn custom_name(&self) -> Option<&str> {
        self.custom_name.as_deref()
    }

    /// Set the custom name
    pub fn set_custom_name(&mut self, name: impl Into<String>) -> &mut Self {
        self.custom_name = Some(name.into());
        self
    }

    /// Get or create the lore list
    pub fn get_or_create_lore(&mut self) -> &mut Vec<String> {
        if self.lore.is_none() {
            self.lore = Some(Vec::new());
        }
        self.lore.as_mut().unwrap()
    }

    /// Get the lore
    pub fn lore(&self) -> Option<&[String]> {
        self.lore.as_deref()
    }

    /// Get the damage value
    pub fn damage(&self) -> Option<i32> {
        self.damage
    }

    /// Set the damage value
    pub fn set_damage(&mut self, damage: i32) -> &mut Self {
        self.damage = Some(damage);
        self
    }

    /// Add an enchantment glint without actual enchantments
    ///
    /// Used for Java-only enchantments to show the glint effect.
    pub fn add_enchantment_glint(&mut self) -> &mut Self {
        self.put_list("ench", Vec::new());
        self
    }

    /// Put a byte value
    pub fn put_byte(&mut self, name: impl Into<String>, value: i8) -> &mut Self {
        self.nbt.insert(name.into(), NbtBuilderValue::Byte(value));
        self
    }

    /// Put an int byte value (convenience for flags)
    pub fn put_byte_int(&mut self, name: impl Into<String>, value: i32) -> &mut Self {
        self.nbt.insert(name.into(), NbtBuilderValue::Byte(value as i8));
        self
    }

    /// Put a short value
    pub fn put_short(&mut self, name: impl Into<String>, value: i16) -> &mut Self {
        self.nbt.insert(name.into(), NbtBuilderValue::Short(value));
        self
    }

    /// Put an int value
    pub fn put_int(&mut self, name: impl Into<String>, value: i32) -> &mut Self {
        self.nbt.insert(name.into(), NbtBuilderValue::Int(value));
        self
    }

    /// Put a long value
    pub fn put_long(&mut self, name: impl Into<String>, value: i64) -> &mut Self {
        self.nbt.insert(name.into(), NbtBuilderValue::Long(value));
        self
    }

    /// Put a string value
    pub fn put_string(&mut self, name: impl Into<String>, value: impl Into<String>) -> &mut Self {
        self.nbt.insert(name.into(), NbtBuilderValue::String(value.into()));
        self
    }

    /// Put a list value
    pub fn put_list(&mut self, name: impl Into<String>, value: Vec<NbtBuilderValue>) -> &mut Self {
        self.nbt.insert(name.into(), NbtBuilderValue::List(value));
        self
    }

    /// Put a compound value
    pub fn put_compound(&mut self, name: impl Into<String>, value: HashMap<String, NbtBuilderValue>) -> &mut Self {
        self.nbt.insert(name.into(), NbtBuilderValue::Compound(value));
        self
    }

    /// Build the final NBT map
    ///
    /// Returns None if no NBT is needed.
    pub fn build(&self) -> Option<HashMap<String, NbtBuilderValue>> {
        let has_lore = self.lore.as_ref().is_some_and(|l| !l.is_empty());
        let has_custom_name = self.custom_name.is_some();
        let has_damage = self.damage.is_some();
        let has_nbt = !self.nbt.is_empty();

        if !has_lore && !has_custom_name && !has_damage && !has_nbt {
            return None;
        }

        let mut result = self.nbt.clone();

        // Build display compound
        if has_custom_name || has_lore {
            let mut display = HashMap::new();
            if let Some(ref name) = self.custom_name {
                display.insert("Name".to_string(), NbtBuilderValue::String(name.clone()));
            }
            if has_lore {
                let lore_values: Vec<NbtBuilderValue> = self.lore
                    .as_ref()
                    .unwrap()
                    .iter()
                    .map(|s| NbtBuilderValue::String(s.clone()))
                    .collect();
                display.insert("Lore".to_string(), NbtBuilderValue::List(lore_values));
            }
            result.insert("display".to_string(), NbtBuilderValue::Compound(display));
        }

        // Add damage
        if let Some(damage) = self.damage {
            result.insert("Damage".to_string(), NbtBuilderValue::Int(damage));
        }

        Some(result)
    }

    /// Create item NBT for nesting (with name, count, damage)
    pub fn create_item_nbt(identifier: &str, count: i32, damage: i32) -> HashMap<String, NbtBuilderValue> {
        let mut builder = HashMap::new();
        builder.insert("Name".to_string(), NbtBuilderValue::String(identifier.to_string()));
        builder.insert("Count".to_string(), NbtBuilderValue::Byte(count as i8));
        builder.insert("Damage".to_string(), NbtBuilderValue::Short(damage as i16));
        builder
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_builder() {
        let builder = BedrockItemBuilder::new();
        assert!(builder.build().is_none());
    }

    #[test]
    fn test_custom_name() {
        let mut builder = BedrockItemBuilder::new();
        builder.set_custom_name("Test Item");
        
        let nbt = builder.build().unwrap();
        assert!(nbt.contains_key("display"));
    }

    #[test]
    fn test_lore() {
        let mut builder = BedrockItemBuilder::new();
        builder.get_or_create_lore().push("Line 1".to_string());
        builder.get_or_create_lore().push("Line 2".to_string());
        
        let nbt = builder.build().unwrap();
        assert!(nbt.contains_key("display"));
    }

    #[test]
    fn test_damage() {
        let mut builder = BedrockItemBuilder::new();
        builder.set_damage(100);
        
        let nbt = builder.build().unwrap();
        assert!(nbt.contains_key("Damage"));
    }

    #[test]
    fn test_put_values() {
        let mut builder = BedrockItemBuilder::new();
        builder.put_byte("Unbreakable", 1);
        builder.put_int("RepairCost", 5);
        builder.put_string("Owner", "Player");
        
        let nbt = builder.build().unwrap();
        assert!(nbt.contains_key("Unbreakable"));
        assert!(nbt.contains_key("RepairCost"));
        assert!(nbt.contains_key("Owner"));
    }

    #[test]
    fn test_create_item_nbt() {
        let nbt = BedrockItemBuilder::create_item_nbt("minecraft:diamond", 64, 0);
        assert!(nbt.contains_key("Name"));
        assert!(nbt.contains_key("Count"));
        assert!(nbt.contains_key("Damage"));
    }
}
