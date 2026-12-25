//! Lets extensions choose player heads that are custom blocks for Bedrock
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserDefineCustomSkullsEvent.java

use crate::event::Event;

/// Called on Geyser's startup when looking for custom skulls. Custom skulls must be registered
/// through this event.
///
/// This event will not be called if the "enable-custom-content" setting is disabled in the Geyser
/// config.
#[derive(Debug, Default)]
pub struct GeyserDefineCustomSkullsEvent {
    textures: Vec<(SkullTextureType, String)>,
}

impl GeyserDefineCustomSkullsEvent {
    /// Registers the given username, UUID, base64 encoded profile, or skin hash as a custom skull
    /// block. Returns false if it already is one.
    pub fn register(&mut self, texture: String, texture_type: SkullTextureType) -> bool {
        let entry = (texture_type, texture);
        let is_new = !self.textures.contains(&entry);
        if is_new {
            self.textures.push(entry);
        }
        is_new
    }

    /// What was registered with this type
    pub fn textures(&self, texture_type: SkullTextureType) -> impl Iterator<Item = &str> {
        let textures = self.textures.iter();
        textures.filter(move |(it, _)| *it == texture_type).map(|(_, texture)| texture.as_str())
    }
}

impl Event for GeyserDefineCustomSkullsEvent {}

/// The type of texture provided
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SkullTextureType {
    Username,
    Uuid,
    Profile,
    SkinHash,
}
