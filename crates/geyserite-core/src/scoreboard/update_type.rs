//! Scoreboard update type
//!
//! Ported from: org/geysermc/geyser/scoreboard/UpdateType.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/scoreboard/UpdateType.java

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateType {
    Remove,
    /// Nothing has changed, it's cool
    Nothing,
    Add,
    /// Hey, something has been updated!
    /// Only used in Objective
    Update,
}
