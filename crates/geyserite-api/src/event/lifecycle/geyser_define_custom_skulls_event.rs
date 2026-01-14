//! Geyser define custom skulls event
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserDefineCustomSkullsEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserDefineCustomSkullsEvent.java

/// Called on Geyser's startup when looking for custom skulls
///
/// Custom skulls must be registered through this event.
///
/// Note: This event will not be called if the "add-non-bedrock-items" setting is
/// disabled in the Geyser config.
pub trait GeyserDefineCustomSkullsEvent {
    /// Registers the given username, UUID, base64 encoded profile, or skin hash as a custom skull block
    ///
    /// # Arguments
    /// * `texture` - The username, UUID, base64 encoded profile, or skin hash
    /// * `texture_type` - The type of texture provided
    fn register(&mut self, texture: String, texture_type: SkullTextureType);
}

/// The type of texture provided for a custom skull
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SkullTextureType {
    /// Minecraft username
    Username,

    /// Player UUID
    Uuid,

    /// Base64 encoded profile data
    Profile,

    /// Skin hash
    SkinHash,
}
