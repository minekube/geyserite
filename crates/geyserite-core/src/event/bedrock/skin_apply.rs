//! Session skin apply event
//!
//! Ported from: org/geysermc/geyser/api/event/bedrock/SessionSkinApplyEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/bedrock/SessionSkinApplyEvent.java

use uuid::Uuid;

use crate::skin::{Cape, Skin, SkinData, SkinGeometry};

/// Event fired when a skin is applied to a player
///
/// Won't be called when a fake player is spawned for a player skull.
///
/// Ported from: org/geysermc/geyser/api/event/bedrock/SessionSkinApplyEvent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/bedrock/SessionSkinApplyEvent.java
#[derive(Debug, Clone)]
pub struct SessionSkinApplyEvent {
    /// Session ID for the connection
    pub session_id: u64,
    /// Player username
    pub username: String,
    /// Player UUID
    pub uuid: Uuid,
    /// Whether the player is using a slim model
    pub slim: bool,
    /// Whether the player is a Bedrock player
    pub bedrock: bool,
    /// Original skin data
    pub original_skin_data: SkinData,
    /// Current skin data (may be modified)
    pub skin_data: SkinData,
}

impl geyserite_api::Event for SessionSkinApplyEvent {}

impl SessionSkinApplyEvent {
    /// Create a new skin apply event
    pub fn new(
        session_id: u64,
        username: impl Into<String>,
        uuid: Uuid,
        slim: bool,
        bedrock: bool,
        skin_data: SkinData,
    ) -> Self {
        Self {
            session_id,
            username: username.into(),
            uuid,
            slim,
            bedrock,
            original_skin_data: skin_data.clone(),
            skin_data,
        }
    }

    /// Get the player username
    pub fn username(&self) -> &str {
        &self.username
    }

    /// Get the player UUID
    pub fn uuid(&self) -> Uuid {
        self.uuid
    }

    /// Check if player is using slim model
    pub fn slim(&self) -> bool {
        self.slim
    }

    /// Check if player is a Bedrock player
    pub fn bedrock(&self) -> bool {
        self.bedrock
    }

    /// Get the original skin data
    pub fn original_skin(&self) -> &SkinData {
        &self.original_skin_data
    }

    /// Get the current skin data
    pub fn skin_data(&self) -> &SkinData {
        &self.skin_data
    }

    /// Change the skin
    pub fn set_skin(&mut self, skin: Skin) {
        self.skin_data.skin = skin;
    }

    /// Change the cape
    pub fn set_cape(&mut self, cape: Cape) {
        self.skin_data.cape = cape;
    }

    /// Change the geometry
    pub fn set_geometry(&mut self, geometry: SkinGeometry) {
        self.skin_data.geometry = geometry;
    }

    /// Change the geometry with name and data
    pub fn set_geometry_named(&mut self, geometry_name: &str, geometry_data: &str) {
        let geometry_json = format!(
            r#"{{"geometry" :{{"default" :"{}"}}}}"#,
            geometry_name
        );
        self.skin_data.geometry = SkinGeometry {
            geometry_name: geometry_json,
            geometry_data: geometry_data.to_string(),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_skin_apply_event() {
        let skin = Skin::new("test_url", vec![0u8; 64 * 64 * 4]);
        let cape = Cape::new("", "", Vec::new());
        let geometry = SkinGeometry::new("geometry.humanoid", "{}");
        let skin_data = SkinData::new(skin, cape, geometry);
        
        let event = SessionSkinApplyEvent::new(
            1,
            "TestPlayer",
            Uuid::new_v4(),
            false,
            true,
            skin_data,
        );

        assert_eq!(event.username(), "TestPlayer");
        assert!(!event.slim());
        assert!(event.bedrock());
    }
}
