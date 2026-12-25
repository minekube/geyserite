//! Public per-connection entity view.
//!
//! Ported from: org/geysermc/geyser/api/entity/type/GeyserEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/8f6a9d20b/api/src/main/java/org/geysermc/geyser/api/entity/type/GeyserEntity.java

use std::any::Any;
use std::sync::Arc;

use uuid::Uuid;

use super::{EntityPropertyValue, GeyserEntityDefinition, Vector3f};
use crate::Identifier;

pub mod player;
pub use player::GeyserPlayerEntity;

/// A unique entity visible to one Bedrock connection.
///
/// The trait deliberately exposes the definition, location, and property
/// mutation hooks needed by spawn listeners without leaking core entity types
/// across the public API boundary.
pub trait GeyserEntity: Any + Send + Sync {
    fn java_id(&self) -> i32;
    fn geyser_id(&self) -> u64;
    fn uuid(&self) -> Uuid;
    fn definition(&self) -> Arc<dyn GeyserEntityDefinition>;
    fn position(&self) -> Vector3f;

    /// Applies a validated entity-property value. `None` restores its
    /// registered default.
    fn update_property(
        &self,
        identifier: &Identifier,
        value: Option<EntityPropertyValue>,
    ) -> Result<(), String>;
}
