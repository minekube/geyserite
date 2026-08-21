//! Event system traits and types
//!
//! Ported from: org/geysermc/geyser/api/event/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/event

use std::any::Any;

pub mod bedrock;
pub mod connection;
pub mod java;
pub mod lifecycle;

pub use bedrock::*;
pub use connection::*;
pub use java::*;
pub use lifecycle::*;

/// Marker trait for events that can be fired on the event bus
///
/// All events must be Any (for downcasting), Send + Sync (for thread safety),
/// and have a 'static lifetime.
///
/// Ported from: org/geysermc/event/Event.java (external library)
/// Link: https://github.com/GeyserMC/Events (conceptually)
pub trait Event: Any + Send + Sync + 'static {}

/// Event registrar for subscribing to events
///
/// Ported from: org/geysermc/geyser/api/event/EventRegistrar.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/EventRegistrar.java
pub trait EventRegistrar {
    /// Subscribe to an event type with a handler function
    ///
    /// # Type Parameters
    /// - `E`: The event type to listen for
    /// - `F`: The handler function type
    ///
    /// # Parameters
    /// - `handler`: Function called when the event is fired
    fn subscribe<E: Event, F>(&self, handler: F)
    where
        F: Fn(&mut E) + Send + Sync + 'static;
}

/// Event bus for firing events to registered subscribers
///
/// Ported from: org/geysermc/geyser/api/event/EventBus.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/EventBus.java
pub trait EventBus {
    /// Fire an event to all registered subscribers
    ///
    /// # Type Parameters
    /// - `E`: The event type being fired
    ///
    /// # Parameters
    /// - `event`: The event instance to fire
    fn fire<E: Event>(&self, event: &mut E);
}
