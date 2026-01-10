//! Fluid types for blocks
//!
//! Ported from: org/geysermc/geyser/level/block/Fluid.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/Fluid.java

/// Represents the different types of fluids in Minecraft
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fluid {
    /// Water fluid
    Water,
    /// Lava fluid
    Lava,
    /// No fluid (empty/air)
    Empty,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fluid_variants() {
        // Test that all variants exist and can be constructed
        let _water = Fluid::Water;
        let _lava = Fluid::Lava;
        let _empty = Fluid::Empty;
    }

    #[test]
    fn test_fluid_equality() {
        assert_eq!(Fluid::Water, Fluid::Water);
        assert_eq!(Fluid::Lava, Fluid::Lava);
        assert_eq!(Fluid::Empty, Fluid::Empty);

        assert_ne!(Fluid::Water, Fluid::Lava);
        assert_ne!(Fluid::Water, Fluid::Empty);
        assert_ne!(Fluid::Lava, Fluid::Empty);
    }

    #[test]
    fn test_fluid_copy() {
        let fluid1 = Fluid::Water;
        let fluid2 = fluid1;
        assert_eq!(fluid1, fluid2);
    }
}
