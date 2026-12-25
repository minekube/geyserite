//! Piston behavior for blocks
//!
//! Ported from: org/geysermc/geyser/level/physics/PistonBehavior.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/physics/PistonBehavior.java

/// Defines how a block behaves when pushed by a piston
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PistonBehavior {
    /// Block can be pushed and pulled normally
    #[default]
    Normal,
    /// Block cannot be moved by pistons
    Block,
    /// Block is destroyed when pushed
    Destroy,
    /// Block can only be pushed, not pulled
    PushOnly,
}

impl PistonBehavior {
    /// All piston behavior values
    pub const VALUES: [PistonBehavior; 4] = [
        PistonBehavior::Normal,
        PistonBehavior::Block,
        PistonBehavior::Destroy,
        PistonBehavior::PushOnly,
    ];

    /// Get piston behavior by name (case-insensitive)
    ///
    /// Returns `Normal` if the name doesn't match any behavior.
    pub fn by_name(name: &str) -> Self {
        let upper = name.to_uppercase();
        match upper.as_str() {
            "NORMAL" => Self::Normal,
            "BLOCK" => Self::Block,
            "DESTROY" => Self::Destroy,
            "PUSH_ONLY" | "PUSHONLY" => Self::PushOnly,
            _ => Self::Normal,
        }
    }

    /// Get the name of this piston behavior in uppercase
    pub fn name(&self) -> &'static str {
        match self {
            Self::Normal => "NORMAL",
            Self::Block => "BLOCK",
            Self::Destroy => "DESTROY",
            Self::PushOnly => "PUSH_ONLY",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_by_name() {
        assert_eq!(PistonBehavior::by_name("normal"), PistonBehavior::Normal);
        assert_eq!(PistonBehavior::by_name("NORMAL"), PistonBehavior::Normal);
        assert_eq!(PistonBehavior::by_name("block"), PistonBehavior::Block);
        assert_eq!(PistonBehavior::by_name("DESTROY"), PistonBehavior::Destroy);
        assert_eq!(PistonBehavior::by_name("push_only"), PistonBehavior::PushOnly);
        assert_eq!(PistonBehavior::by_name("PUSHONLY"), PistonBehavior::PushOnly);
        assert_eq!(PistonBehavior::by_name("invalid"), PistonBehavior::Normal);
    }

    #[test]
    fn test_name() {
        assert_eq!(PistonBehavior::Normal.name(), "NORMAL");
        assert_eq!(PistonBehavior::Block.name(), "BLOCK");
        assert_eq!(PistonBehavior::Destroy.name(), "DESTROY");
        assert_eq!(PistonBehavior::PushOnly.name(), "PUSH_ONLY");
    }

    #[test]
    fn test_values() {
        assert_eq!(PistonBehavior::VALUES.len(), 4);
        assert_eq!(PistonBehavior::VALUES[0], PistonBehavior::Normal);
        assert_eq!(PistonBehavior::VALUES[3], PistonBehavior::PushOnly);
    }
}
