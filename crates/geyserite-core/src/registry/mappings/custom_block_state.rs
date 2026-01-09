//! Custom block state mapping
//!
//! Ported from: org/geysermc/geyser/registry/mappings/util/CustomBlockStateMapping.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/util/CustomBlockStateMapping.java

use crate::block::custom::{BoxComponent, CustomBlockState};

/// Custom block state mapping
///
/// Contains a custom block state and a potentially null extended collision box.
///
/// Ported from: org/geysermc/geyser/registry/mappings/util/CustomBlockStateMapping.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/mappings/util/CustomBlockStateMapping.java
#[derive(Debug, Clone)]
pub struct CustomBlockStateMappingEntry {
    /// The state of the block
    pub state: CustomBlockState,
    /// The extended collision box of the block (if any)
    pub extended_collision_box: Option<BoxComponent>,
}

impl CustomBlockStateMappingEntry {
    /// Create a new custom block state mapping
    pub fn new(state: CustomBlockState) -> Self {
        Self {
            state,
            extended_collision_box: None,
        }
    }

    /// Create with an extended collision box
    pub fn with_extended_collision(state: CustomBlockState, extended_collision_box: BoxComponent) -> Self {
        Self {
            state,
            extended_collision_box: Some(extended_collision_box),
        }
    }

    /// Get the state
    pub fn state(&self) -> &CustomBlockState {
        &self.state
    }

    /// Get the extended collision box
    pub fn extended_collision_box(&self) -> Option<&BoxComponent> {
        self.extended_collision_box.as_ref()
    }

    /// Check if there's an extended collision box
    pub fn has_extended_collision(&self) -> bool {
        self.extended_collision_box.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_state_mapping() {
        let state = CustomBlockState::new("test_block");
        let mapping = CustomBlockStateMappingEntry::new(state);

        assert!(!mapping.has_extended_collision());
        assert!(mapping.extended_collision_box().is_none());
    }

    #[test]
    fn test_with_extended_collision() {
        let state = CustomBlockState::new("test_block");
        let collision = BoxComponent::new(0.0, 0.0, 0.0, 16.0, 16.0, 16.0);
        let mapping = CustomBlockStateMappingEntry::with_extended_collision(state, collision);

        assert!(mapping.has_extended_collision());
        assert!(mapping.extended_collision_box().is_some());
    }
}
