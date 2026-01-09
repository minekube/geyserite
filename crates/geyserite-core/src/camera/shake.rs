//! Camera shake types
//!
//! Ported from: org/geysermc/geyser/api/bedrock/camera/CameraShake.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/bedrock/camera/CameraShake.java

/// Camera shake type
///
/// Ported from: org/geysermc/geyser/api/bedrock/camera/CameraShake.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/bedrock/camera/CameraShake.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CameraShakeType {
    /// Positional shake - camera moves around
    Positional,
    /// Rotational shake - camera rotates
    Rotational,
}

impl CameraShakeType {
    /// Get the protocol ID for this shake type
    pub fn id(&self) -> u8 {
        match self {
            Self::Positional => 0,
            Self::Rotational => 1,
        }
    }

    /// Create from protocol ID
    pub fn from_id(id: u8) -> Option<Self> {
        match id {
            0 => Some(Self::Positional),
            1 => Some(Self::Rotational),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_shake_type() {
        assert_eq!(CameraShakeType::Positional.id(), 0);
        assert_eq!(CameraShakeType::Rotational.id(), 1);

        assert_eq!(CameraShakeType::from_id(0), Some(CameraShakeType::Positional));
        assert_eq!(CameraShakeType::from_id(1), Some(CameraShakeType::Rotational));
        assert_eq!(CameraShakeType::from_id(2), None);
    }
}
