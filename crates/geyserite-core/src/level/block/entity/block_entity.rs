//! Block entity
//!
//! Ported from: org/geysermc/geyser/level/block/entity/BlockEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/entity/BlockEntity.java

use bedrockrs_shared::world::vector::Vector3;
use std::collections::HashMap;

/// Block entity
///
/// Ported from: org/geysermc/geyser/level/block/entity/BlockEntity.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/entity/BlockEntity.java
pub trait BlockEntity {
    fn position(&self) -> Vector3<i32>;
    fn nbt(&self) -> &HashMap<String, nbtx::Value>;
}
