//! Fluid types
//!
//! Ported from: org/geysermc/geyser/level/block/Fluid.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/Fluid.java
//!
//! Simple enumeration of fluid types in Minecraft.

/// Fluid types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Fluid {
    /// Water fluid
    Water,
    /// Lava fluid
    Lava,
    /// No fluid (empty/air)
    #[default]
    Empty,
}

impl Fluid {
    /// Check if this is water
    pub fn is_water(&self) -> bool {
        matches!(self, Fluid::Water)
    }

    /// Check if this is lava
    pub fn is_lava(&self) -> bool {
        matches!(self, Fluid::Lava)
    }

    /// Check if this is empty
    pub fn is_empty(&self) -> bool {
        matches!(self, Fluid::Empty)
    }

    /// Check if this is any fluid (water or lava)
    pub fn is_fluid(&self) -> bool {
        !self.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fluid() {
        assert!(Fluid::Water.is_water());
        assert!(!Fluid::Water.is_lava());
        assert!(Fluid::Water.is_fluid());
        
        assert!(Fluid::Lava.is_lava());
        assert!(Fluid::Lava.is_fluid());
        
        assert!(Fluid::Empty.is_empty());
        assert!(!Fluid::Empty.is_fluid());
    }

    #[test]
    fn test_default() {
        assert_eq!(Fluid::default(), Fluid::Empty);
    }
}
