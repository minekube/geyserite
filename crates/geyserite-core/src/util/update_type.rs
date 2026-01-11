//! Update type
//!
//! Ported from: org/geysermc/geyser/util/UpdateType.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/UpdateType.java

/// Update type for configuration changes
///
/// Ported from: org/geysermc/geyser/util/UpdateType.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/UpdateType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UpdateType {
    Full,
    Partial,
}
