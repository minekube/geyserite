//! Fluid types
//!
//! Ported from: org/geysermc/geyser/level/block/Fluid.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/Fluid.java

/// Type of fluid
///
/// Ported from: org/geysermc/geyser/level/block/Fluid.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/Fluid.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fluid {
    /// Water fluid
    Water,
    /// Lava fluid
    Lava,
    /// No fluid (empty/air)
    Empty,
}
