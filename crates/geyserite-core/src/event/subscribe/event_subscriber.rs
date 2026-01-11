//! Event subscriber
//!
//! Ported from: org/geysermc/geyser/event/subscribe/EventSubscriber.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/event/subscribe/EventSubscriber.java

/// Event subscriber trait
///
/// Ported from: org/geysermc/geyser/event/subscribe/EventSubscriber.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/event/subscribe/EventSubscriber.java
pub trait EventSubscriber<T> {
    fn on_event(&self, event: &T);
}
