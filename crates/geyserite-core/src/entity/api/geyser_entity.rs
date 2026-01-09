//! GeyserEntity API trait
//!
//! Ported from: org/geysermc/geyser/api/entity/type/GeyserEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/entity/type/GeyserEntity.java

use std::any::Any;

/// Represents a unique instance of an entity.
///
/// Each connection has its own set of entities - no two connections will share
/// the same GeyserEntity instance.
///
/// Ported from: org/geysermc/geyser/api/entity/type/GeyserEntity.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/entity/type/GeyserEntity.java
/// Type alias for entity property identifier
pub type GeyserEntityProperty<T> = std::marker::PhantomData<T>;

/// Represents a unique instance of an entity.
///
/// Each connection has its own set of entities - no two connections will share
/// the same GeyserEntity instance.
pub trait GeyserEntity: Send + Sync {
    /// Get the entity ID that the server has assigned to this entity
    fn java_id(&self) -> i32;

    /// Update an entity property with a new value
    ///
    /// If the new value is None, the property is reset to the default value.
    fn update_property(&mut self, property_name: &str, value: Box<dyn Any + Send + Sync>);

    /// Update multiple properties with just one update packet
    fn update_properties_batched(&mut self, updates: Vec<(String, Box<dyn Any + Send + Sync>)>, immediate: bool);
}

/// Position vector (x, y, z)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vector3f {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vector3f {
    /// Create a new vector
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    /// Zero vector
    pub fn zero() -> Self {
        Self::new(0.0, 0.0, 0.0)
    }
}

impl Default for Vector3f {
    fn default() -> Self {
        Self::zero()
    }
}

/// Represents a player entity
///
/// Ported from: org/geysermc/geyser/api/entity/type/player/GeyserPlayerEntity.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/entity/type/player/GeyserPlayerEntity.java
pub trait GeyserPlayerEntity: GeyserEntity {
    /// Get the position of the player, as known to the Java server
    fn position(&self) -> Vector3f;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vector3f() {
        let v = Vector3f::new(1.0, 2.0, 3.0);
        assert_eq!(v.x, 1.0);
        assert_eq!(v.y, 2.0);
        assert_eq!(v.z, 3.0);
    }
}
