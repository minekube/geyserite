//! Extension-specific event bus
//!
//! Ported from: org/geysermc/geyser/api/event/ExtensionEventBus.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/ExtensionEventBus.java

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::Arc;

use parking_lot::RwLock;

type HandlerFn = Arc<dyn Fn(&dyn Any) + Send + Sync>;

/// Extension-specific event bus
///
/// Allows extensions to subscribe to and fire events.
///
/// Ported from: org/geysermc/geyser/api/event/ExtensionEventBus.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/ExtensionEventBus.java
pub struct ExtensionEventBus {
    handlers: RwLock<HashMap<TypeId, Vec<HandlerFn>>>,
}

impl ExtensionEventBus {
    /// Create a new extension event bus
    pub fn new() -> Self {
        Self {
            handlers: RwLock::new(HashMap::new()),
        }
    }

    /// Subscribe to an event type
    pub fn subscribe<E: 'static, F>(&self, handler: F)
    where
        F: Fn(&E) + Send + Sync + 'static,
    {
        let boxed: HandlerFn = Arc::new(move |event: &dyn Any| {
            if let Some(e) = event.downcast_ref::<E>() {
                handler(e);
            }
        });

        self.handlers
            .write()
            .entry(TypeId::of::<E>())
            .or_default()
            .push(boxed);
    }

    /// Fire an event to all subscribers
    pub fn fire<E: 'static>(&self, event: &E) {
        let handlers = self.handlers.read();
        if let Some(event_handlers) = handlers.get(&TypeId::of::<E>()) {
            for handler in event_handlers {
                handler(event);
            }
        }
    }

    /// Unregister all event handlers
    pub fn unregister_all(&self) {
        self.handlers.write().clear();
    }

    /// Get the number of registered event types
    pub fn registered_event_count(&self) -> usize {
        self.handlers.read().len()
    }
}

impl Default for ExtensionEventBus {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct TestEvent {
        value: i32,
    }

    #[test]
    fn test_subscribe_and_fire() {
        let bus = ExtensionEventBus::new();
        let counter = Arc::new(AtomicUsize::new(0));
        let counter_clone = counter.clone();

        bus.subscribe(move |_event: &TestEvent| {
            counter_clone.fetch_add(1, Ordering::SeqCst);
        });

        bus.fire(&TestEvent { value: 42 });
        assert_eq!(counter.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn test_unregister_all() {
        let bus = ExtensionEventBus::new();
        bus.subscribe(|_: &TestEvent| {});
        assert_eq!(bus.registered_event_count(), 1);

        bus.unregister_all();
        assert_eq!(bus.registered_event_count(), 0);
    }
}
