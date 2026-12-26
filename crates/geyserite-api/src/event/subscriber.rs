//! What a subscription consists of, and what its handler did with an event
//!
//! Ported from: org/geysermc/geyser/api/event/EventSubscriber.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/EventSubscriber.java
//!
//! PostOrder, Subscribe, OwnedSubscriber and FireResult are from <https://github.com/GeyserMC/Events>.

use std::any::{type_name, Any, TypeId};
use std::error::Error;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;

use crate::Event;

/// When a handler is called, compared to the others of the same event
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum PostOrder {
    /// Before all others
    First,
    Early,
    #[default]
    Normal,
    Late,
    /// After all others, to see what became of the event
    Last,
}

/// How a handler is called
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Subscribe {
    pub order: PostOrder,
    /// Calls the handler for a cancelled event as well
    pub ignore_cancelled: bool,
}

pub type HandlerError = Box<dyn Error + Send + Sync>;

/// What a handler returns: nothing, or a result if it can fail
pub trait HandlerResult {
    fn into_result(self) -> Result<(), HandlerError>;
}

/// Like the handlers of Java, which are all `void`
impl HandlerResult for () {
    /// See above, such a handler of Java can't fail without an exception
    fn into_result(self) -> Result<(), HandlerError> {
        Ok(())
    }
}

impl<E: Into<HandlerError>> HandlerResult for Result<(), E> {
    fn into_result(self) -> Result<(), HandlerError> {
        self.map_err(Into::into)
    }
}

type Handler = Box<dyn Fn(&mut dyn Any) -> Result<(), HandlerError> + Send + Sync>;

struct Subscription {
    owner: Arc<str>,
    event: TypeId,
    event_name: &'static str,
    subscribe: Subscribe,
    handler: Handler,
}

/// A handler that is subscribed to an event
#[derive(Clone)]
pub struct EventSubscriber(Arc<Subscription>);

impl EventSubscriber {
    pub fn new<E, F, R>(owner: Arc<str>, subscribe: Subscribe, handler: F) -> Self
    where
        E: Event,
        F: Fn(&mut E) -> R + Send + Sync + 'static,
        R: HandlerResult,
    {
        let handler = move |event: &mut dyn Any| match event.downcast_mut() {
            Some(event) => handler(event).into_result(),
            None => Ok(()),
        };
        Self(Arc::new(Subscription {
            owner,
            event: TypeId::of::<E>(),
            event_name: type_name::<E>().rsplit("::").next().unwrap_or_default(),
            subscribe,
            handler: Box::new(handler),
        }))
    }

    /// Who subscribed: the id of an extension, or Geyser
    pub fn owner(&self) -> &str {
        &self.0.owner
    }

    pub fn event(&self) -> TypeId {
        self.0.event
    }

    pub fn event_name(&self) -> &'static str {
        self.0.event_name
    }

    pub fn order(&self) -> PostOrder {
        self.0.subscribe.order
    }

    pub fn ignore_cancelled(&self) -> bool {
        self.0.subscribe.ignore_cancelled
    }

    /// Calls the handler. A panic is an error of the handler too, like any exception in Java.
    pub fn invoke<E: Event>(&self, event: &mut E) -> Result<(), HandlerError> {
        catch_unwind(AssertUnwindSafe(|| (self.0.handler)(event))).unwrap_or_else(|panic| {
            let message = panic.downcast_ref::<String>().map(String::as_str);
            Err(message.or(panic.downcast_ref::<&str>().copied()).unwrap_or("the handler panicked").into())
        })
    }
}

impl PartialEq for EventSubscriber {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for EventSubscriber {}

/// The handlers that failed. The others got the event nevertheless.
#[derive(Default)]
pub struct FireResult {
    pub errors: Vec<(EventSubscriber, HandlerError)>,
}

impl FireResult {
    pub fn success(&self) -> bool {
        self.errors.is_empty()
    }
}
