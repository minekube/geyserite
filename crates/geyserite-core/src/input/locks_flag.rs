//! Client input locks flags
//!
//! Ported from: org/geysermc/geyser/input/InputLocksFlag.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/input/InputLocksFlag.java
//!
//! Taken from:
//! - https://gist.github.com/wan-adrian/e919b46be3889d865801eb8883407587
//! - https://github.com/PowerNukkitX/PowerNukkitX/blob/master/src/main/java/cn/nukkit/network/protocol/types/ClientInputLocksFlag.java

/// Client input locks flag
///
/// Represents flags that can lock specific player inputs on the Bedrock client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum InputLocksFlag {
    /// Reset all locks
    Reset = 0,
    /// Lock camera movement
    Camera = 2,
    /// Lock all movement
    Movement = 4,
    /// Lock lateral movement (strafe)
    LateralMovement = 16,
    /// Lock sneaking
    Sneak = 32,
    /// Lock jumping
    Jump = 64,
    /// Lock mounting entities/vehicles
    Mount = 128,
    /// Lock dismounting
    Dismount = 256,
    /// Lock moving forward
    MoveForward = 512,
    /// Lock moving backward
    MoveBackward = 1024,
    /// Lock moving left
    MoveLeft = 2048,
    /// Lock moving right
    MoveRight = 4096,
}

impl InputLocksFlag {
    /// Get the offset/bit value for this flag
    pub fn offset(self) -> u32 {
        self as u32
    }

    /// Create from an offset value
    pub fn from_offset(offset: u32) -> Option<Self> {
        match offset {
            0 => Some(Self::Reset),
            2 => Some(Self::Camera),
            4 => Some(Self::Movement),
            16 => Some(Self::LateralMovement),
            32 => Some(Self::Sneak),
            64 => Some(Self::Jump),
            128 => Some(Self::Mount),
            256 => Some(Self::Dismount),
            512 => Some(Self::MoveForward),
            1024 => Some(Self::MoveBackward),
            2048 => Some(Self::MoveLeft),
            4096 => Some(Self::MoveRight),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_offsets() {
        assert_eq!(InputLocksFlag::Reset.offset(), 0);
        assert_eq!(InputLocksFlag::Camera.offset(), 2);
        assert_eq!(InputLocksFlag::Movement.offset(), 4);
        assert_eq!(InputLocksFlag::LateralMovement.offset(), 16);
        assert_eq!(InputLocksFlag::Sneak.offset(), 32);
        assert_eq!(InputLocksFlag::Jump.offset(), 64);
        assert_eq!(InputLocksFlag::Mount.offset(), 128);
        assert_eq!(InputLocksFlag::Dismount.offset(), 256);
        assert_eq!(InputLocksFlag::MoveForward.offset(), 512);
        assert_eq!(InputLocksFlag::MoveBackward.offset(), 1024);
        assert_eq!(InputLocksFlag::MoveLeft.offset(), 2048);
        assert_eq!(InputLocksFlag::MoveRight.offset(), 4096);
    }

    #[test]
    fn test_from_offset() {
        assert_eq!(InputLocksFlag::from_offset(0), Some(InputLocksFlag::Reset));
        assert_eq!(InputLocksFlag::from_offset(2), Some(InputLocksFlag::Camera));
        assert_eq!(InputLocksFlag::from_offset(4096), Some(InputLocksFlag::MoveRight));
        assert_eq!(InputLocksFlag::from_offset(9999), None);
    }
}
