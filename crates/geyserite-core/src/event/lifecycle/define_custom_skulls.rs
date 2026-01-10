//! Custom skull definition event
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserDefineCustomSkullsEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserDefineCustomSkullsEvent.java

use geyserite_api::event::Event;

/// Called on Geyser's startup when looking for custom skulls.
/// Custom skulls must be registered through this event.
///
/// This event will not be called if the "add-non-bedrock-items" setting is disabled
/// in the Geyser config.
pub trait GeyserDefineCustomSkullsEvent: Event {
    /// Registers the given username, UUID, base64 encoded profile, or skin hash
    /// as a custom skull block
    ///
    /// # Arguments
    ///
    /// * `texture` - The username, UUID, base64 encoded profile, or skin hash
    /// * `type` - The type of texture provided
    fn register(&mut self, texture: String, skull_type: SkullTextureType);
}

/// The type of texture provided for a custom skull
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SkullTextureType {
    /// Minecraft username
    Username,
    /// Player UUID
    Uuid,
    /// Base64 encoded profile
    Profile,
    /// Skin hash
    SkinHash,
}

#[cfg(test)]
mod tests {
    use super::*;

    // Mock implementation for testing
    struct MockDefineCustomSkullsEvent {
        registered: Vec<(String, SkullTextureType)>,
    }

    impl Event for MockDefineCustomSkullsEvent {}

    impl GeyserDefineCustomSkullsEvent for MockDefineCustomSkullsEvent {
        fn register(&mut self, texture: String, skull_type: SkullTextureType) {
            self.registered.push((texture, skull_type));
        }
    }

    #[test]
    fn test_skull_texture_type_variants() {
        let username = SkullTextureType::Username;
        let uuid = SkullTextureType::Uuid;
        let profile = SkullTextureType::Profile;
        let skin_hash = SkullTextureType::SkinHash;

        assert_ne!(username, uuid);
        assert_ne!(uuid, profile);
        assert_ne!(profile, skin_hash);
    }

    #[test]
    fn test_register_username() {
        let mut event = MockDefineCustomSkullsEvent {
            registered: vec![],
        };

        event.register("Notch".to_string(), SkullTextureType::Username);

        assert_eq!(event.registered.len(), 1);
        assert_eq!(event.registered[0].0, "Notch");
        assert_eq!(event.registered[0].1, SkullTextureType::Username);
    }

    #[test]
    fn test_register_uuid() {
        let mut event = MockDefineCustomSkullsEvent {
            registered: vec![],
        };

        let uuid = "069a79f4-44e9-4726-a5be-fca90e38aaf5";
        event.register(uuid.to_string(), SkullTextureType::Uuid);

        assert_eq!(event.registered.len(), 1);
        assert_eq!(event.registered[0].0, uuid);
        assert_eq!(event.registered[0].1, SkullTextureType::Uuid);
    }

    #[test]
    fn test_register_profile() {
        let mut event = MockDefineCustomSkullsEvent {
            registered: vec![],
        };

        let profile = "eyJ0ZXh0dXJlcyI6eyJTS0lOIjp7InVybCI6Imh0dHA6Ly90ZXh0dXJlcy5taW5lY3JhZnQubmV0L3RleHR1cmUvIn19fQ==";
        event.register(profile.to_string(), SkullTextureType::Profile);

        assert_eq!(event.registered.len(), 1);
        assert_eq!(event.registered[0].0, profile);
        assert_eq!(event.registered[0].1, SkullTextureType::Profile);
    }

    #[test]
    fn test_register_skin_hash() {
        let mut event = MockDefineCustomSkullsEvent {
            registered: vec![],
        };

        let hash = "1234567890abcdef";
        event.register(hash.to_string(), SkullTextureType::SkinHash);

        assert_eq!(event.registered.len(), 1);
        assert_eq!(event.registered[0].0, hash);
        assert_eq!(event.registered[0].1, SkullTextureType::SkinHash);
    }

    #[test]
    fn test_register_multiple() {
        let mut event = MockDefineCustomSkullsEvent {
            registered: vec![],
        };

        event.register("Notch".to_string(), SkullTextureType::Username);
        event.register(
            "069a79f4-44e9-4726-a5be-fca90e38aaf5".to_string(),
            SkullTextureType::Uuid,
        );
        event.register("profile123".to_string(), SkullTextureType::Profile);

        assert_eq!(event.registered.len(), 3);
        assert_eq!(event.registered[0].1, SkullTextureType::Username);
        assert_eq!(event.registered[1].1, SkullTextureType::Uuid);
        assert_eq!(event.registered[2].1, SkullTextureType::Profile);
    }
}
