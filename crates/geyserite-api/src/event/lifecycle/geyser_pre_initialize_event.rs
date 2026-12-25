//! Geyser pre initialize event
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserPreInitializeEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserPreInitializeEvent.java

/// Geyser pre initialize event
///
/// Fired before Geyser starts initialization
///
/// Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserPreInitializeEvent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserPreInitializeEvent.java
#[derive(Debug, Clone)]
pub struct GeyserPreInitializeEvent;

impl crate::event::Event for GeyserPreInitializeEvent {}
