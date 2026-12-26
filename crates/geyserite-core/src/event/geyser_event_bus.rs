//! Ported from: org/geysermc/geyser/event/GeyserEventBus.java
//! Ported from: org/geysermc/geyser/event/GeyserEventSubscriber.java
//! Ported from: org/geysermc/geyser/event/GeyserEventRegistrar.java
//! Ported from: org/geysermc/geyser/extension/event/GeyserExtensionEventBus.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/event/GeyserEventBus.java
//!
//! What it does with the handlers is BaseBusImpl of <https://github.com/GeyserMC/Events>.

use std::any::TypeId;
use std::collections::HashMap;
use std::sync::Arc;

use geyserite_api::{Event, EventBus, EventRegistrar, EventSubscriber, FireResult, HandlerResult, Subscribe};
use parking_lot::RwLock;

use crate::session::GeyserSession;
use crate::telemetry::EndReason;

/// The event bus of Geyser, which subscribes for one owner. Clones share their handlers.
#[derive(Clone)]
pub struct GeyserEventBus {
    /// In the order they are called
    subscribers: Arc<RwLock<HashMap<TypeId, Vec<EventSubscriber>>>>,
    owner: Arc<str>,
}

impl GeyserEventBus {
    pub fn new() -> Self {
        // The ids of extensions are lowercase, so this is nobody else
        Self { subscribers: Arc::default(), owner: "Geyser".into() }
    }

    /// The same bus, for the handlers of somebody else
    pub fn owned_by(&self, owner: &str) -> Self {
        Self { subscribers: self.subscribers.clone(), owner: owner.into() }
    }

    /// Fires an event the player can't go on without. If a handler fails, they have to leave.
    pub fn fire_event_else_kick<E: Event>(&self, event: &mut E, session: &GeyserSession) {
        if !self.fire(event).success() {
            session.telemetry().ends_because(EndReason::Extension);
            session.disconnect("Internal server error occurred! Please contact a server administrator.");
        }
    }
}

impl Default for GeyserEventBus {
    fn default() -> Self {
        Self::new()
    }
}

impl EventRegistrar for GeyserEventBus {
    fn subscribe_with<E, F, R>(&self, subscribe: Subscribe, handler: F) -> EventSubscriber
    where
        E: Event,
        F: Fn(&mut E) -> R + Send + Sync + 'static,
        R: HandlerResult,
    {
        let subscriber = EventSubscriber::new(self.owner.clone(), subscribe, handler);
        let mut subscribers = self.subscribers.write();
        let subscribers = subscribers.entry(TypeId::of::<E>()).or_default();
        let index = subscribers.partition_point(|other| other.order() <= subscribe.order);
        subscribers.insert(index, subscriber.clone());
        subscriber
    }

    fn unregister_all(&self) {
        // They may use the bus when they are dropped, so not while it is locked
        let mut gone = Vec::new();
        for subscribers in self.subscribers.write().values_mut() {
            gone.extend(subscribers.extract_if(.., |subscriber| subscriber.owner() == &*self.owner));
        }
    }
}

impl EventBus for GeyserEventBus {
    fn fire<E: Event>(&self, event: &mut E) -> FireResult {
        let result = self.fire_silently(event);
        for (subscriber, error) in &result.errors {
            tracing::error!(
                "An exception occurred while executing event {} for subscriber {}: {error}",
                subscriber.event_name(),
                subscriber.owner(),
            );
        }
        result
    }

    fn fire_silently<E: Event>(&self, event: &mut E) -> FireResult {
        let mut result = FireResult::default();
        // Without the lock, as a handler may subscribe or fire as well
        for subscriber in self.subscribers::<E>() {
            if event.is_cancelled() && !subscriber.ignore_cancelled() {
                continue;
            }
            if let Err(error) = subscriber.invoke(event) {
                result.errors.push((subscriber, error));
            }
        }
        result
    }

    fn unsubscribe(&self, subscriber: &EventSubscriber) {
        if let Some(subscribers) = self.subscribers.write().get_mut(&subscriber.event()) {
            subscribers.retain(|other| other != subscriber);
        }
    }

    fn subscribers<E: Event>(&self) -> Vec<EventSubscriber> {
        self.subscribers.read().get(&TypeId::of::<E>()).cloned().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geyserite_api::PostOrder;

    #[derive(Default)]
    struct TestEvent {
        calls: Vec<&'static str>,
        cancelled: bool,
    }

    impl Event for TestEvent {
        fn is_cancelled(&self) -> bool {
            self.cancelled
        }
    }

    fn fire(bus: &GeyserEventBus) -> Vec<&'static str> {
        let mut event = TestEvent::default();
        assert!(bus.fire(&mut event).success());
        event.calls
    }

    #[test]
    fn handlers_are_called_in_their_order() {
        let bus = GeyserEventBus::new();
        let orders = [
            (PostOrder::Last, "last"),
            (PostOrder::Normal, "normal"),
            (PostOrder::First, "first"),
            (PostOrder::Late, "late"),
            (PostOrder::Early, "early"),
            (PostOrder::Normal, "second normal"),
        ];
        for (order, name) in orders {
            let subscribe = Subscribe { order, ..Default::default() };
            bus.subscribe_with(subscribe, move |event: &mut TestEvent| event.calls.push(name));
        }
        assert_eq!(fire(&bus), ["first", "early", "normal", "second normal", "late", "last"]);
    }

    #[test]
    fn a_cancelled_event_skips_the_handlers_that_ignore_it() {
        let bus = GeyserEventBus::new();
        let cancel = |order, name, cancelled| {
            let ignore_cancelled = name == "restores";
            bus.subscribe_with(Subscribe { order, ignore_cancelled }, move |event: &mut TestEvent| {
                event.calls.push(name);
                event.cancelled = cancelled;
            });
        };
        cancel(PostOrder::First, "cancels", true);
        cancel(PostOrder::Early, "is skipped", false);
        cancel(PostOrder::Normal, "restores", false);
        cancel(PostOrder::Late, "cancels again", true);
        assert_eq!(fire(&bus), ["cancels", "restores", "cancels again"]);
    }

    #[test]
    fn a_handler_that_fails_does_not_stop_the_others() {
        let bus = GeyserEventBus::new();
        let extension = bus.owned_by("broken");
        extension.subscribe(|_: &mut TestEvent| anyhow::bail!("no database"));
        extension.subscribe(|event: &mut TestEvent| {
            assert!(event.cancelled, "not cancelled");
        });
        bus.subscribe(|event: &mut TestEvent| event.calls.push("called"));

        let mut event = TestEvent::default();
        let result = bus.fire(&mut event);
        assert_eq!(event.calls, ["called"]);
        assert!(!result.success());
        let errors: Vec<_> =
            result.errors.iter().map(|(subscriber, error)| (subscriber.owner(), error.to_string())).collect();
        assert_eq!(errors, [("broken", "no database".to_owned()), ("broken", "not cancelled".to_owned())]);
    }

    #[test]
    fn handlers_leave_alone_or_with_their_owner() {
        let bus = GeyserEventBus::new();
        let (one, two) = (bus.owned_by("one"), bus.owned_by("two"));
        let subscriber = one.subscribe(|event: &mut TestEvent| event.calls.push("one"));
        one.subscribe(|event: &mut TestEvent| event.calls.push("also one"));
        two.subscribe(|event: &mut TestEvent| event.calls.push("two"));
        assert_eq!((subscriber.owner(), subscriber.event_name()), ("one", "TestEvent"));

        bus.unsubscribe(&subscriber);
        assert_eq!(fire(&bus), ["also one", "two"]);
        one.unregister_all();
        assert_eq!(fire(&bus), ["two"]);
        assert_eq!(bus.subscribers::<TestEvent>().len(), 1);
    }

    #[test]
    fn a_handler_can_use_the_bus_when_it_is_dropped() {
        struct Goodbye(GeyserEventBus);

        impl Drop for Goodbye {
            fn drop(&mut self) {
                // Waiting for the lock would never end in the thread that has it
                assert!(self.0.subscribers.try_write().is_some(), "the bus is locked");
                self.0.subscribe(|event: &mut TestEvent| event.calls.push("goodbye"));
            }
        }

        let bus = GeyserEventBus::new();
        let extension = bus.owned_by("extension");
        let goodbye = Goodbye(bus.clone());
        extension.subscribe(move |event: &mut TestEvent| {
            let _ = &goodbye;
            event.calls.push("extension");
        });
        assert_eq!(fire(&bus), ["extension"]);
        extension.unregister_all();
        assert_eq!(fire(&bus), ["goodbye"]);
    }

    #[test]
    fn a_handler_can_subscribe() {
        let bus = GeyserEventBus::new();
        let inner = bus.clone();
        bus.subscribe(move |_: &mut TestEvent| {
            inner.subscribe(|event: &mut TestEvent| event.calls.push("inner"));
        });
        assert!(fire(&bus).is_empty());
        assert_eq!(fire(&bus), ["inner"]);
    }

    #[tokio::test]
    async fn a_player_leaves_when_an_event_they_need_fails() {
        let session = GeyserSession::shared_for_test().await;
        let bus = GeyserEventBus::new();
        bus.fire_event_else_kick(&mut TestEvent::default(), &session);
        assert!(!session.is_closed());
        bus.subscribe(|_: &mut TestEvent| Err::<(), _>("broken"));
        bus.fire_event_else_kick(&mut TestEvent::default(), &session);
        assert!(session.is_closed());
    }
}
