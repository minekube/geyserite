//! The items that the code refers to
//!
//! What an item does in the translation is in `translator::item`.
//!
//! Ported from: org/geysermc/geyser/item/type/Item.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/item/type

use std::sync::RwLock;

/// Base item definition
///
/// Represents a Minecraft item with its properties.
#[derive(Debug)]
pub struct Item {
    /// Java Edition identifier (e.g., "minecraft:diamond_sword")
    pub java_identifier: String,
    /// Java Edition numeric ID (set during registration)
    java_id: RwLock<Option<i32>>,
    /// Attack damage for tools/weapons
    pub attack_damage: i32,
    /// Maximum stack size
    pub max_stack_size: i32,
    /// Maximum durability (0 for items without durability)
    pub max_damage: i32,
}

impl Item {
    /// Create a new item
    pub fn new(java_identifier: impl Into<String>) -> Self {
        Self {
            java_identifier: java_identifier.into(),
            java_id: RwLock::new(None),
            attack_damage: 0,
            max_stack_size: 64,
            max_damage: 0,
        }
    }

    /// Create with builder
    pub fn with_builder(java_identifier: impl Into<String>, builder: ItemBuilder) -> Self {
        Self {
            java_identifier: java_identifier.into(),
            java_id: RwLock::new(None),
            attack_damage: builder.attack_damage,
            max_stack_size: builder.max_stack_size,
            max_damage: builder.max_damage,
        }
    }

    /// Get the Java ID
    pub fn java_id(&self) -> Option<i32> {
        *self.java_id.read().unwrap()
    }

    /// Set the Java ID (called during registration)
    pub fn set_java_id(&self, id: i32) {
        let mut guard = self.java_id.write().unwrap();
        if guard.is_some() {
            panic!("Item ID has already been set for {}", self.java_identifier);
        }
        *guard = Some(id);
    }
}

impl Clone for Item {
    fn clone(&self) -> Self {
        Self {
            java_identifier: self.java_identifier.clone(),
            java_id: RwLock::new(*self.java_id.read().unwrap()),
            attack_damage: self.attack_damage,
            max_stack_size: self.max_stack_size,
            max_damage: self.max_damage,
        }
    }
}

/// Builder for Item
#[derive(Debug, Clone, Default)]
pub struct ItemBuilder {
    /// Attack damage
    pub attack_damage: i32,
    /// Max stack size
    pub max_stack_size: i32,
    /// Max damage (durability)
    pub max_damage: i32,
}

impl ItemBuilder {
    /// Create a new builder
    pub fn new() -> Self {
        Self {
            attack_damage: 0,
            max_stack_size: 64,
            max_damage: 0,
        }
    }

    /// Set attack damage
    pub fn attack_damage(mut self, damage: f64) -> Self {
        // Bedrock edition does not support attack damage being a double
        self.attack_damage = damage as i32;
        self
    }

    /// Set max stack size
    pub fn max_stack_size(mut self, size: i32) -> Self {
        self.max_stack_size = size;
        self
    }

    /// Set max damage (durability)
    pub fn max_damage(mut self, damage: i32) -> Self {
        self.max_damage = damage;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_item_creation() {
        let item = Item::new("minecraft:diamond_sword");
        assert_eq!(item.java_identifier, "minecraft:diamond_sword");
        assert!(item.java_id().is_none());
    }

    #[test]
    fn test_item_builder() {
        let builder = ItemBuilder::new()
            .attack_damage(7.0)
            .max_stack_size(1)
            .max_damage(1561);
        
        let item = Item::with_builder("minecraft:diamond_sword", builder);
        assert_eq!(item.attack_damage, 7);
        assert_eq!(item.max_stack_size, 1);
        assert_eq!(item.max_damage, 1561);
    }
}
