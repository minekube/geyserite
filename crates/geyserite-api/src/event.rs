//! Event system traits
//!
//! Ported from: org/geysermc/geyser/api/event/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/event

use std::any::Any;

/// Marker trait for all events in Geyserite
pub trait Event: Any + Send + Sync + 'static {}

/// Event registrar for subscribing to events
pub trait EventRegistrar: Send + Sync {
    /// Subscribe to events of type E
    fn subscribe<E: Event, F>(&self, handler: F)
    where
        F: Fn(&E) + Send + Sync + 'static;
}

/// Event bus for firing and subscribing to events
pub trait EventBus: EventRegistrar {
    /// Fire an event to all subscribers
    fn fire<E: Event>(&self, event: &E);
}

// Lifecycle events
/// Fired before Geyser initializes
pub struct GeyserPreInitializeEvent;
impl Event for GeyserPreInitializeEvent {}

/// Fired after Geyser initializes
pub struct GeyserPostInitializeEvent;
impl Event for GeyserPostInitializeEvent {}

/// Fired when Geyser shuts down
pub struct GeyserShutdownEvent;
impl Event for GeyserShutdownEvent {}
