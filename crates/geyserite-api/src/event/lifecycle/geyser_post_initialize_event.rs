//! Geyser post initialize event
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserPostInitializeEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserPostInitializeEvent.java

use crate::Event;

/// Geyser post initialize event
///
/// Fired after Geyser has completed initialization
///
/// Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserPostInitializeEvent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserPostInitializeEvent.java
#[derive(Debug, Clone)]
pub struct GeyserPostInitializeEvent;

impl Event for GeyserPostInitializeEvent {}
