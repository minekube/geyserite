//! Camera perspective types
//!
//! Ported from: org/geysermc/geyser/api/bedrock/camera/CameraPerspective.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/bedrock/camera/CameraPerspective.java

/// Camera perspective for Bedrock clients
///
/// Ported from: org/geysermc/geyser/api/bedrock/camera/CameraPerspective.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/bedrock/camera/CameraPerspective.java
///
/// All perspectives except for FREE are locked to the player's head,
/// and are therefore relative to the player's position and rotation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CameraPerspective {
    /// First person view
    FirstPerson,
    /// Free camera (not locked to player)
    Free,
    /// Third person view from behind
    ThirdPerson,
    /// Third person view from front
    ThirdPersonFront,
}

impl CameraPerspective {
    /// Get the Bedrock identifier for this perspective
    pub fn id(&self) -> &'static str {
        match self {
            Self::FirstPerson => "minecraft:first_person",
            Self::Free => "minecraft:free",
            Self::ThirdPerson => "minecraft:third_person",
            Self::ThirdPersonFront => "minecraft:third_person_front",
        }
    }

    /// Create from Bedrock identifier
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "minecraft:first_person" => Some(Self::FirstPerson),
            "minecraft:free" => Some(Self::Free),
            "minecraft:third_person" => Some(Self::ThirdPerson),
            "minecraft:third_person_front" => Some(Self::ThirdPersonFront),
            _ => None,
        }
    }

    /// Check if this perspective is locked to the player
    pub fn is_locked_to_player(&self) -> bool {
        !matches!(self, Self::Free)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_perspective_ids() {
        assert_eq!(CameraPerspective::FirstPerson.id(), "minecraft:first_person");
        assert_eq!(CameraPerspective::Free.id(), "minecraft:free");
        assert_eq!(CameraPerspective::ThirdPerson.id(), "minecraft:third_person");
        assert_eq!(CameraPerspective::ThirdPersonFront.id(), "minecraft:third_person_front");
    }

    #[test]
    fn test_from_id() {
        assert_eq!(
            CameraPerspective::from_id("minecraft:first_person"),
            Some(CameraPerspective::FirstPerson)
        );
        assert_eq!(
            CameraPerspective::from_id("minecraft:free"),
            Some(CameraPerspective::Free)
        );
        assert_eq!(
            CameraPerspective::from_id("invalid"),
            None
        );
    }

    #[test]
    fn test_locked_to_player() {
        assert!(CameraPerspective::FirstPerson.is_locked_to_player());
        assert!(CameraPerspective::ThirdPerson.is_locked_to_player());
        assert!(!CameraPerspective::Free.is_locked_to_player());
    }
}
