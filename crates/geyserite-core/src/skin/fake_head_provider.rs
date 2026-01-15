//! Fake head provider for player heads
//!
//! Ported from: org/geysermc/geyser/skin/FakeHeadProvider.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/skin/FakeHeadProvider.java

/// Provides fake heads for Bedrock clients to display player heads
pub struct FakeHeadProvider;

impl FakeHeadProvider {
    /// Creates a fake head entity for a player head block
    pub fn create_fake_head(_texture: &str, _x: i32, _y: i32, _z: i32) -> FakeHeadEntity {
        // TODO: Create fake entity that looks like a player head
        // - Generate unique entity ID
        // - Set position to block location
        // - Apply head texture
        FakeHeadEntity {
            entity_id: 0,
            texture: String::new(),
        }
    }

    /// Removes a fake head entity
    pub fn remove_fake_head(_entity_id: i64) {
        // TODO: Send RemoveEntityPacket
    }
}

/// Fake entity representing a player head
pub struct FakeHeadEntity {
    pub entity_id: i64,
    pub texture: String,
}
