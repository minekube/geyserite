//! Geyser post reload event
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserPostReloadEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserPostReloadEvent.java

/// Geyser post reload event
///
/// Fired after Geyser configuration has been reloaded
///
/// Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserPostReloadEvent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserPostReloadEvent.java
#[derive(Debug, Clone)]
pub struct GeyserPostReloadEvent;

impl crate::event::Event for GeyserPostReloadEvent {}
