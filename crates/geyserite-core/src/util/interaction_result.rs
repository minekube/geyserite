//! Interaction result types
//!
//! Ported from: org/geysermc/geyser/util/InteractionResult.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/InteractionResult.java
//!
//! Used as a mirror of Java Edition's own interaction enum.

/// Result of an entity or block interaction
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InteractionResult {
    /// Action was consumed but no swing animation
    Consume,
    /// Action does nothing, or is not a priority
    Pass,
    /// Action does something, and should trigger swing animation
    Success,
}

impl InteractionResult {
    /// Check if this result consumes the action (prevents further processing)
    pub fn consumes_action(&self) -> bool {
        matches!(self, InteractionResult::Consume | InteractionResult::Success)
    }

    /// Check if this result should trigger a swing animation
    pub fn should_swing(&self) -> bool {
        matches!(self, InteractionResult::Success)
    }

    /// Convert from a boolean (true = Success, false = Pass)
    pub fn from_bool(value: bool) -> Self {
        if value {
            InteractionResult::Success
        } else {
            InteractionResult::Pass
        }
    }
}

impl Default for InteractionResult {
    fn default() -> Self {
        InteractionResult::Pass
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_consumes_action() {
        assert!(InteractionResult::Consume.consumes_action());
        assert!(!InteractionResult::Pass.consumes_action());
        assert!(InteractionResult::Success.consumes_action());
    }

    #[test]
    fn test_should_swing() {
        assert!(!InteractionResult::Consume.should_swing());
        assert!(!InteractionResult::Pass.should_swing());
        assert!(InteractionResult::Success.should_swing());
    }

    #[test]
    fn test_from_bool() {
        assert_eq!(InteractionResult::from_bool(true), InteractionResult::Success);
        assert_eq!(InteractionResult::from_bool(false), InteractionResult::Pass);
    }
}
