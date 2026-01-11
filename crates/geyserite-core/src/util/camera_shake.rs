//! Camera shake
//!
//! Ported from: org/geysermc/geyser/util/CameraShake.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/CameraShake.java

/// Camera shake types
///
/// Ported from: org/geysermc/geyser/util/CameraShake.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/CameraShake.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CameraShake {
    Positional,
    Rotational,
}
