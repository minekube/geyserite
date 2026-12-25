//! Ported from: org/geysermc/geyser/network/MessageDispatchTest.java
//!
//! `stringLengthPrefixBeyondBufferIsRejected` is with the codec, in the API crate.

use geyserite_protocol_java::packets::ClientboundCustomPayloadPacket;

use super::*;
use crate::translator::protocol::java::JavaCustomPayloadTranslator;
use crate::translator::PacketTranslator;

#[tokio::test]
async fn handlers_are_called_once_per_payload() {
    let session = GeyserSession::shared_for_test().await;
    let decoded = Counter::default();
    let handlers = [Counter::default(), Counter::default()];
    for handler in &handlers {
        let decoded = decoded.clone();
        let factory = move |buffer: &mut _| {
            decoded.0.fetch_add(1, Ordering::Relaxed);
            XuidMessage::read(buffer)
        };
        let builder = event(&session).define(&xuid_channel(), factory);
        builder.clientbound(handler.handler(HandlerState::Unhandled)).register().unwrap();
    }

    receive_xuid(&session);
    assert_eq!(decoded.count(), 1, "once per message type, not once per handler");
    assert_eq!(handlers.map(|handler| handler.count()), [1, 1]);
}

#[tokio::test]
async fn later_handlers_see_the_changes_of_earlier_ones() {
    let session = GeyserSession::shared_for_test().await;
    let calls = Counter::default();
    for (before, after) in [("test-xuid", "changed"), ("changed", "changed again")] {
        let count = calls.handler(HandlerState::Unhandled);
        define_xuid(&session)
            .clientbound(move |message| {
                assert_eq!(message.xuid, before);
                message.xuid = after.into();
                count(message)
            })
            .register()
            .unwrap();
    }
    receive_xuid(&session);
    assert_eq!(calls.count(), 2);
}

#[tokio::test]
async fn extensions_get_payloads_without_floodgate() {
    let session = GeyserSession::shared_for_test().await;
    let handled = Counter::default();
    define_xuid(&session).clientbound(handled.handler(HandlerState::Unhandled)).register().unwrap();

    for channel in ["geyser_test:xuid", "geyser_test:other"] {
        let packet = ClientboundCustomPayloadPacket { channel: channel.into(), data: payload("test-xuid") };
        JavaCustomPayloadTranslator.translate(&session, packet);
    }
    assert_eq!(handled.count(), 1);
}

#[tokio::test]
async fn a_handled_message_ends_there() {
    let session = GeyserSession::shared_for_test().await;
    let (first, second) = (Counter::default(), Counter::default());
    define_xuid(&session).clientbound(first.handler(HandlerState::Handled)).register().unwrap();
    define_xuid(&session).clientbound(second.handler(HandlerState::Unhandled)).register().unwrap();
    receive_xuid(&session);
    assert_eq!((first.count(), second.count()), (1, 0));
}
