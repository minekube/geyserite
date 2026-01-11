//! Interaction result enum
//!
//! Ported from: org/geysermc/geyser/util/InteractionResult.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/InteractionResult.java

/// Result of an interaction (mirror of Java Edition's interaction enum)
///
/// Ported from: org/geysermc/geyser/util/InteractionResult.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/InteractionResult.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InteractionResult {
    /// The action consumes the interaction
    Consume,
    /// The action does nothing, or is not a priority
    Pass,
    /// The action does something and no other action should be processed
    Success,
}

impl InteractionResult {
    /// Check if this result consumes the action
    ///
    /// # Returns
    /// True if the action is consumed (Consume or Success)
    pub fn consumes_action(&self) -> bool {
        matches!(self, InteractionResult::Consume | InteractionResult::Success)
    }

    /// Check if this result should trigger a hand swing animation
    ///
    /// # Returns
    /// True if this is a Success result
    pub fn should_swing(&self) -> bool {
        matches!(self, InteractionResult::Success)
    }
}
