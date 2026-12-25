//! Geyser pre reload event
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserPreReloadEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserPreReloadEvent.java

/// Geyser pre reload event
///
/// Fired before Geyser configuration is reloaded
///
/// Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserPreReloadEvent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserPreReloadEvent.java
#[derive(Debug, Clone)]
pub struct GeyserPreReloadEvent;

impl crate::event::Event for GeyserPreReloadEvent {}
