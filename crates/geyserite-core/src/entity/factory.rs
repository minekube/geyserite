//! Entity factory trait
//!
//! Ported from: org/geysermc/geyser/entity/factory/EntityFactory.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/factory/EntityFactory.java

use crate::entity::{Entity, EntitySpawnContext};

/// Represents a constructor to create an entity
///
/// The factory takes an EntitySpawnContext which contains all the data needed
/// to spawn the entity. This consolidates the previously separate parameters
/// into a single context object.
pub trait EntityFactory<T: Entity>: Send + Sync {
    /// Create an entity from a spawn context
    fn create(&self, context: EntitySpawnContext) -> T;
}
