//! Ported from: org/geysermc/geyser/network/MessageRegistrationOrderTest.java

use geyserite_api::network::message::MessagePriority;
use geyserite_api::MessageDirection;
use parking_lot::Mutex;

use super::*;

#[derive(Clone, Default)]
struct Order(Arc<Mutex<Vec<&'static str>>>);

impl Order {
    fn handler(&self, name: &'static str) -> impl Fn(&mut XuidMessage) -> HandlerResult + Send + Sync + 'static {
        let order = self.0.clone();
        move |_| {
            order.lock().push(name);
            Ok(HandlerState::Unhandled)
        }
    }

    /// Who got a message, in this order
    fn receive(&self, session: &GeyserSession) -> Vec<&'static str> {
        receive_xuid(session);
        std::mem::take(&mut *self.0.lock())
    }
}

fn not_called(_: &mut XuidMessage) -> HandlerResult {
    panic!("this is only for serverbound messages")
}

#[tokio::test]
async fn the_priority_decides() {
    let session = GeyserSession::shared_for_test().await;
    let order = Order::default();
    for (name, priority) in
        [("early", MessagePriority::Early), ("late", MessagePriority::Late), ("normal", MessagePriority::Normal)]
    {
        define_xuid(&session).clientbound_at(priority, order.handler(name)).register().unwrap();
    }
    assert_eq!(order.receive(&session), ["early", "normal", "late"]);
}

#[tokio::test]
async fn tags_place_handlers() {
    let session = GeyserSession::shared_for_test().await;
    let order = Order::default();
    let define = |name| define_xuid(&session).clientbound(order.handler(name));
    define("monitor").tag("monitor").register().unwrap();
    define("initial").tag("initial-handler").before("monitor").register().unwrap();
    define("tail").tag("tail").after("monitor").register().unwrap();
    define("untagged").register().unwrap();
    define_xuid(&session).clientbound_at(MessagePriority::Early, order.handler("early")).register().unwrap();
    assert_eq!(order.receive(&session), ["early", "initial", "monitor", "tail", "untagged"]);
}

#[tokio::test]
async fn each_direction_has_an_order_of_its_own() {
    let session = GeyserSession::shared_for_test().await;
    let order = Order::default();
    define_xuid(&session).clientbound_at(MessagePriority::Early, order.handler("early")).register().unwrap();
    let late = define_xuid(&session).clientbound_at(MessagePriority::Late, order.handler("late"));
    late.serverbound_at(MessagePriority::First, not_called).register().unwrap();
    let both = order.handler("both");
    define_xuid(&session)
        .bidirectional(move |message, direction| {
            assert_eq!(direction, MessageDirection::Clientbound);
            both(message)
        })
        .register()
        .unwrap();
    define_xuid(&session).serverbound(not_called).register().unwrap();
    assert_eq!(order.receive(&session), ["early", "both", "late"]);
}

#[tokio::test]
async fn anchors_can_point_at_handlers_that_come_later() {
    let session = GeyserSession::shared_for_test().await;
    let order = Order::default();
    let define = |name| define_xuid(&session).clientbound(order.handler(name)).tag(name);
    define("middle").after("first").before("last").register().unwrap();
    define("last").register().unwrap();
    define("first").before("last").register().unwrap();
    define("second").after("first").before("missing").register().unwrap();
    assert_eq!(order.receive(&session), ["first", "second", "middle", "last"]);
}

#[tokio::test]
async fn an_anchor_can_be_a_whole_extension() {
    let session = GeyserSession::shared_for_test().await;
    let order = Order::default();
    let define = |name, extension| define_xuid(&session).clientbound(order.handler(name)).extension(extension);
    define("last", "a").after("b:*").register().unwrap();
    define("first", "a").before("b:*").register().unwrap();
    define("one", "b").register().unwrap();
    assert_eq!(define("two", "b").register().unwrap(), "b:XuidMessage#1");
    assert_eq!(order.receive(&session), ["first", "one", "two", "last"]);

    // Whoever registers later still finds their place
    define("three", "b").register().unwrap();
    assert_eq!(order.receive(&session), ["first", "one", "two", "three", "last"]);
}

#[tokio::test]
async fn a_loop_falls_back_to_the_priority() {
    let session = GeyserSession::shared_for_test().await;
    let order = Order::default();
    let define = |name, priority| define_xuid(&session).clientbound_at(priority, order.handler(name)).tag(name);
    define("a", MessagePriority::Normal).before("b").register().unwrap();
    define("b", MessagePriority::Early).before("a").register().unwrap();
    assert_eq!(order.receive(&session), ["b", "a"]);
}
