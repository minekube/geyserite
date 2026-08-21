//! Public marker for player entity views.
//!
//! Ported from: org/geysermc/geyser/api/entity/type/player/GeyserPlayerEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/8f6a9d20b/api/src/main/java/org/geysermc/geyser/api/entity/type/player/GeyserPlayerEntity.java

use super::super::GeyserEntity;

/// A [`GeyserEntity`] representing a player.
///
/// The Java API deliberately adds no methods here; it exists as a stable marker for event and
/// extension APIs that need to distinguish player views from other entity views.
pub trait GeyserPlayerEntity: GeyserEntity {}

#[cfg(test)]
mod tests {
    use super::GeyserPlayerEntity;
    use crate::entity::{EntityPropertyValue, GeyserEntity, GeyserEntityDefinition, Vector3f};
    use crate::Identifier;
    use std::sync::Arc;
    use uuid::Uuid;

    struct Player;

    impl GeyserEntity for Player {
        fn java_id(&self) -> i32 { 1 }
        fn geyser_id(&self) -> u64 { 2 }
        fn uuid(&self) -> Uuid { Uuid::nil() }
        fn definition(&self) -> Arc<dyn GeyserEntityDefinition> { panic!("marker test does not query definition") }
        fn position(&self) -> Vector3f { Vector3f::default() }
        fn update_property(&self, _: &Identifier, _: Option<EntityPropertyValue>) -> Result<(), String> { Ok(()) }
    }

    impl GeyserPlayerEntity for Player {}

    #[test]
    fn player_marker_is_a_geyser_entity() {
        fn accepts_player(_: &dyn GeyserPlayerEntity) {}
        accepts_player(&Player);
    }
}
