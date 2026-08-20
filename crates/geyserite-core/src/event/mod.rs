//! Event bus implementation
//!
//! Ported from: org/geysermc/geyser/event/GeyserEventBus.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/event/GeyserEventBus.java

pub mod bedrock;
pub mod connection;
pub mod lifecycle;
pub mod registrar;
pub mod subscribe;
// Note: Java's GeyserEventSubscriber is part of the event system's internal implementation
// that tracks subscriptions with post-order and cancellation support. In Rust, our simplified
// event bus handles subscriptions directly. A more sophisticated implementation could add
// post-order priorities and cancellation support if needed.
#[path = "r#type/mod.rs"]
pub mod r#type;

pub use bedrock::SessionSkinApplyEvent;
pub use connection::{
    BedrockPingEvent, BedrockPingEventData, Cancellable, ConnectionEvent, ConnectionEventData,
    ConnectionRequestEvent,
};
#[allow(deprecated)]
pub use lifecycle::{
    GeyserDefineCommandsEvent, GeyserDefineCommandsEventImpl, GeyserDefineCustomBlocksEvent,
    GeyserDefineCustomSkullsEvent, GeyserLoadResourcePacksEvent, GeyserPostInitializeEvent,
    GeyserPostReloadEvent, GeyserPreInitializeEvent, GeyserPreReloadEvent,
    GeyserRegisterPermissionCheckersEvent, GeyserRegisterPermissionCheckersEventImpl,
    GeyserRegisterPermissionsEvent, GeyserShutdownEvent, SkullTextureType,
};
pub use registrar::GeyserEventRegistrar;

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::Arc;

use parking_lot::RwLock;
use geyserite_api::{Event, EventBus, EventRegistrar};

type HandlerFn = Arc<dyn Fn(&dyn Any) + Send + Sync>;

/// Geyser's event bus implementation
pub struct GeyserEventBus {
    handlers: RwLock<HashMap<TypeId, Vec<HandlerFn>>>,
}

impl GeyserEventBus {
    pub fn new() -> Self {
        Self {
            handlers: RwLock::new(HashMap::new()),
        }
    }
}

impl Default for GeyserEventBus {
    fn default() -> Self {
        Self::new()
    }
}

impl EventRegistrar for GeyserEventBus {
    fn subscribe<E: Event, F>(&self, handler: F)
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
}

impl EventBus for GeyserEventBus {
    fn fire<E: Event>(&self, event: &E) {
        let handlers = self.handlers.read();
        if let Some(event_handlers) = handlers.get(&TypeId::of::<E>()) {
            for handler in event_handlers {
                handler(event);
            }
        }
    }
}
