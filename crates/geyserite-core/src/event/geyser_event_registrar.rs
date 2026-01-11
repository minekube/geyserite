//! Geyser event registrar
//!
//! Ported from: org/geysermc/geyser/event/GeyserEventRegistrar.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/event/GeyserEventRegistrar.java

use std::sync::Arc;

/// Geyser event registrar
///
/// Ported from: org/geysermc/geyser/event/GeyserEventRegistrar.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/event/GeyserEventRegistrar.java
pub trait GeyserEventRegistrar {
    fn extension(&self) -> Arc<dyn std::any::Any + Send + Sync>;
}
