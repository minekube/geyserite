//! Projectile entity types
//!
//! Ported from:
//! - org/geysermc/geyser/entity/type/ThrowableItemEntity.java
//! - org/geysermc/geyser/entity/type/TridentEntity.java
//! - org/geysermc/geyser/entity/type/FishingHookEntity.java
//! - org/geysermc/geyser/entity/type/ThrownPotionEntity.java
//! - org/geysermc/geyser/entity/type/ThrowableEggEntity.java
//! - org/geysermc/geyser/entity/type/AbstractWindChargeEntity.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/type

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, AtomicU32, Ordering};

/// Throwable item entity (eggs, snowballs, ender pearls, etc.)
///
/// Used for any projectile entity that looks like an item.
pub struct ThrowableItemEntity {
    /// Geyser entity ID
    geyser_id: u64,
    /// Entity type identifier
    entity_type: &'static str,
    /// Age in ticks since spawn
    age: AtomicU32,
    /// Is invisible
    is_invisible: AtomicBool,
}

impl ThrowableItemEntity {
    /// Create a new throwable item entity
    pub fn new(geyser_id: u64, entity_type: &'static str) -> Self {
        Self {
            geyser_id,
            entity_type,
            age: AtomicU32::new(0),
            is_invisible: AtomicBool::new(true), // Initially invisible
        }
    }

    /// Tick the entity (handle visibility)
    pub fn draw_tick(&self) {
        let age = self.age.fetch_add(1, Ordering::Relaxed) + 1;
        // Projectiles are invisible for first 2 ticks to prevent blocking player's view
        self.is_invisible.store(age < 2, Ordering::Relaxed);
    }

    /// Get current invisible state
    pub fn is_invisible(&self) -> bool {
        self.is_invisible.load(Ordering::Relaxed)
    }

    /// Get entity type
    pub fn entity_type(&self) -> &'static str {
        self.entity_type
    }

    /// Get geyser ID
    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
    }
}

/// Trident entity (thrown trident projectile)
pub struct TridentEntity {
    /// Geyser entity ID
    geyser_id: u64,
    /// Is in ground
    is_in_ground: AtomicBool,
}

impl TridentEntity {
    /// Create a new trident entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            geyser_id,
            is_in_ground: AtomicBool::new(false),
        }
    }

    /// Set if trident is in ground
    pub fn set_in_ground(&self, in_ground: bool) {
        self.is_in_ground.store(in_ground, Ordering::Relaxed);
    }

    /// Check if in ground
    pub fn is_in_ground(&self) -> bool {
        self.is_in_ground.load(Ordering::Relaxed)
    }

    /// Get geyser ID
    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
    }
}

/// Fishing hook entity (fishing bobber)
pub struct FishingHookEntity {
    /// Geyser entity ID
    geyser_id: u64,
    /// Is hooked to an entity
    is_hooked: AtomicBool,
    /// Is in water
    is_in_water: AtomicBool,
    /// Owner (caster) Bedrock entity ID
    owner_bedrock_id: AtomicI64,
    /// Target (hooked entity) Bedrock entity ID
    target_bedrock_id: AtomicI64,
}

impl FishingHookEntity {
    /// Bounding box half-width
    pub const BOUNDING_BOX_SIZE: f32 = 0.125;
    /// Gravity when not in water
    pub const GRAVITY: f32 = 0.03;
    /// Drag coefficient
    pub const DRAG: f32 = 0.92;

    /// Create a new fishing hook entity
    pub fn new(geyser_id: u64, owner_geyser_id: u64) -> Self {
        Self {
            geyser_id,
            is_hooked: AtomicBool::new(false),
            is_in_water: AtomicBool::new(false),
            owner_bedrock_id: AtomicI64::new(owner_geyser_id as i64),
            target_bedrock_id: AtomicI64::new(0),
        }
    }

    /// Set the hooked entity
    pub fn set_hooked_entity(&self, entity_geyser_id: Option<u64>) {
        match entity_geyser_id {
            Some(id) => {
                self.target_bedrock_id.store(id as i64, Ordering::Relaxed);
                self.is_hooked.store(true, Ordering::Relaxed);
            }
            None => {
                self.is_hooked.store(false, Ordering::Relaxed);
            }
        }
    }

    /// Check if hooked
    pub fn is_hooked(&self) -> bool {
        self.is_hooked.load(Ordering::Relaxed)
    }

    /// Set in water state
    pub fn set_in_water(&self, in_water: bool) {
        self.is_in_water.store(in_water, Ordering::Relaxed);
    }

    /// Check if in water
    pub fn is_in_water(&self) -> bool {
        self.is_in_water.load(Ordering::Relaxed)
    }

    /// Get owner Bedrock entity ID
    pub fn owner_bedrock_id(&self) -> i64 {
        self.owner_bedrock_id.load(Ordering::Relaxed)
    }

    /// Get geyser ID
    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
    }
}

/// Thrown potion entity
pub struct ThrownPotionEntity {
    /// Geyser entity ID
    geyser_id: u64,
    /// Potion type/data
    potion_type: AtomicI32,
}

impl ThrownPotionEntity {
    /// Create a new thrown potion entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            geyser_id,
            potion_type: AtomicI32::new(0),
        }
    }

    /// Set potion type
    pub fn set_potion_type(&self, potion_type: i32) {
        self.potion_type.store(potion_type, Ordering::Relaxed);
    }

    /// Get potion type
    pub fn potion_type(&self) -> i32 {
        self.potion_type.load(Ordering::Relaxed)
    }

    /// Get geyser ID
    pub fn geyser_id(&self) -> u64 {
        self.geyser_id
    }
}

/// Thrown egg entity
pub struct ThrowableEggEntity {
    /// Inner throwable item entity
    inner: ThrowableItemEntity,
}

impl ThrowableEggEntity {
    /// Create a new thrown egg entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            inner: ThrowableItemEntity::new(geyser_id, "minecraft:egg"),
        }
    }

    /// Get geyser ID
    pub fn geyser_id(&self) -> u64 {
        self.inner.geyser_id()
    }
}

/// Abstract base for wind charge entities (wind charge, breeze wind charge)
///
/// Note that, as of 1.21, a wind charge entity does not actually implement the thrown item.
/// We're just reusing the "hide until far away" aspect from ThrowableItemEntity.
///
/// Ported from: org/geysermc/geyser/entity/type/AbstractWindChargeEntity.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/AbstractWindChargeEntity.java
pub struct AbstractWindChargeEntity {
    /// Inner throwable item entity (for visibility handling)
    inner: ThrowableItemEntity,
}

impl AbstractWindChargeEntity {
    /// Create a new wind charge entity
    pub fn new(geyser_id: u64, entity_type: &'static str) -> Self {
        Self {
            inner: ThrowableItemEntity::new(geyser_id, entity_type),
        }
    }

    /// Create a new regular wind charge entity
    pub fn wind_charge(geyser_id: u64) -> Self {
        Self::new(geyser_id, "minecraft:wind_charge")
    }

    /// Create a new breeze wind charge entity
    pub fn breeze_wind_charge(geyser_id: u64) -> Self {
        Self::new(geyser_id, "minecraft:breeze_wind_charge")
    }

    /// Tick the entity (handle visibility)
    pub fn tick(&self) {
        self.inner.draw_tick();
    }

    /// Get drag coefficient
    ///
    /// Always returns 1.0 for wind charges, even in water. As of 1.21.
    pub fn get_drag(&self) -> f32 {
        1.0
    }

    /// Get current invisible state
    pub fn is_invisible(&self) -> bool {
        self.inner.is_invisible()
    }

    /// Get entity type
    pub fn entity_type(&self) -> &'static str {
        self.inner.entity_type()
    }

    /// Get geyser ID
    pub fn geyser_id(&self) -> u64 {
        self.inner.geyser_id()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_throwable_item_visibility() {
        let entity = ThrowableItemEntity::new(1, "minecraft:snowball");
        assert!(entity.is_invisible());
        
        entity.draw_tick(); // age = 1
        assert!(entity.is_invisible());
        
        entity.draw_tick(); // age = 2
        assert!(!entity.is_invisible());
    }

    #[test]
    fn test_fishing_hook_hooked() {
        let hook = FishingHookEntity::new(1, 100);
        assert!(!hook.is_hooked());

        hook.set_hooked_entity(Some(50));
        assert!(hook.is_hooked());

        hook.set_hooked_entity(None);
        assert!(!hook.is_hooked());
    }

    #[test]
    fn test_wind_charge_entity() {
        let wind_charge = AbstractWindChargeEntity::wind_charge(1);
        assert_eq!(wind_charge.entity_type(), "minecraft:wind_charge");
        assert_eq!(wind_charge.get_drag(), 1.0); // Always 1.0, even in water
        assert!(wind_charge.is_invisible()); // Initially invisible

        // Test visibility after ticks
        wind_charge.tick();
        wind_charge.tick();
        assert!(!wind_charge.is_invisible()); // Visible after 2 ticks
    }

    #[test]
    fn test_breeze_wind_charge() {
        let wind_charge = AbstractWindChargeEntity::breeze_wind_charge(2);
        assert_eq!(wind_charge.entity_type(), "minecraft:breeze_wind_charge");
        assert_eq!(wind_charge.geyser_id(), 2);
    }
}
