//! Event bus
//!
//! Ported from: org/geysermc/geyser/event/bus/EventBus.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/event/bus/EventBus.java

/// Event bus trait
///
/// Ported from: org/geysermc/geyser/event/bus/EventBus.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/event/bus/EventBus.java
pub trait EventBus<T> {
    fn fire(&self, event: T);
    fn subscribe<F>(&self, listener: F) where F: Fn(&T) + Send + Sync + 'static;
}
