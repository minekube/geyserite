//! Event system traits and types
//!
//! Ported from: org/geysermc/geyser/api/event/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/event

use std::any::Any;

pub mod bedrock;
pub mod connection;
pub mod java;
pub mod lifecycle;
mod subscriber;

pub use bedrock::*;
pub use connection::*;
pub use java::*;
pub use lifecycle::*;
pub use subscriber::{EventSubscriber, FireResult, HandlerError, HandlerResult, PostOrder, Subscribe};

/// An event of the bus
///
/// Event and Cancellable are from <https://github.com/GeyserMC/Events>.
pub trait Event: Any + Send + Sync {
    /// Whether the handlers that come next don't get the event any more, unless they
    /// [ask for it](Subscribe::ignore_cancelled). Only for events that can be cancelled.
    fn is_cancelled(&self) -> bool {
        false
    }
}

/// Subscribes to events for somebody, like an extension
///
/// Ported from: org/geysermc/geyser/api/event/EventRegistrar.java
/// Ported from: org/geysermc/geyser/api/event/ExtensionEventBus.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/EventRegistrar.java
pub trait EventRegistrar {
    /// Calls the handler for every event of its type. Java's base classes, like that of all events
    /// with a connection, have no counterpart: each event needs a handler of its own.
    fn subscribe<E, F, R>(&self, handler: F) -> EventSubscriber
    where
        E: Event,
        F: Fn(&mut E) -> R + Send + Sync + 'static,
        R: HandlerResult,
    {
        self.subscribe_with(Subscribe::default(), handler)
    }

    /// [`subscribe`](Self::subscribe) with an order, or also for cancelled events
    fn subscribe_with<E, F, R>(&self, subscribe: Subscribe, handler: F) -> EventSubscriber
    where
        E: Event,
        F: Fn(&mut E) -> R + Send + Sync + 'static,
        R: HandlerResult;

    /// Removes every handler that was subscribed through this
    fn unregister_all(&self);
}

/// Gives events to the handlers that are subscribed to them
///
/// Ported from: org/geysermc/geyser/api/event/EventBus.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/EventBus.java
pub trait EventBus {
    /// Calls the handlers and logs their errors
    fn fire<E: Event>(&self, event: &mut E) -> FireResult;

    /// Calls the handlers without logging their errors
    fn fire_silently<E: Event>(&self, event: &mut E) -> FireResult;

    fn unsubscribe(&self, subscriber: &EventSubscriber);

    /// The handlers of an event in the order they are called
    fn subscribers<E: Event>(&self) -> Vec<EventSubscriber>;
}
