//! Ported from: org/geysermc/geyser/network/NetworkExceptionTest.java
//!
//! `doubleRegisterThrows` doesn't compile here, which the documentation of `HandlerBuilder` tests.

use std::error::Error;

use geyserite_api::{
    GeyserConnection, MessageDirection, NetworkApiError, NetworkApiErrorKind, PacketFlag, ProtocolState,
};

use super::*;
use crate::network::api::{any_bedrock_channel, bedrock_channel};
use crate::session::lifecycle::SessionConnection;

fn unhandled(_: &mut XuidMessage) -> HandlerResult {
    Ok(HandlerState::Unhandled)
}

/// What a handler ends in that fails like this
async fn dispatch(handler: impl Fn(&mut XuidMessage) -> HandlerResult + Send + Sync + 'static) -> NetworkApiError {
    let session = GeyserSession::shared_for_test().await;
    define_xuid(&session).clientbound(handler).register().unwrap();
    session.network().handle_custom_payload("geyser_test:xuid", &payload("test-xuid")).unwrap_err()
}

struct Empty;

impl Message for Empty {
    fn encode(&self, _: &mut ByteBufMessageBuffer) -> Result<(), BoxError> {
        Ok(())
    }
}

#[tokio::test]
async fn a_registration_needs_a_handler() {
    let session = GeyserSession::shared_for_test().await;
    let error = define_xuid(&session).register().unwrap_err();
    assert_eq!(error.kind(), NetworkApiErrorKind::Registration);
    assert_eq!(error.responsible(), None);
    let text = error.to_string();
    assert!(text.starts_with("[Geyser Network API]"), "{text}");
    for method in ["clientbound", "serverbound", "bidirectional"] {
        assert!(text.contains(method), "{text}");
    }
}

#[tokio::test]
async fn bidirectional_and_sided_handlers_dont_mix() {
    let session = GeyserSession::shared_for_test().await;
    let builder = define_xuid(&session).bidirectional(|_, _| Ok(HandlerState::Unhandled)).clientbound(unhandled);
    let text = builder.register().unwrap_err().to_string();
    assert!(text.contains("bidirectional") && text.contains("clientbound"), "{text}");
}

#[tokio::test]
async fn tags_have_rules() {
    let session = GeyserSession::shared_for_test().await;
    let error = |tag: &str| define_xuid(&session).clientbound(unhandled).tag(tag).register().unwrap_err().to_string();
    assert!(error("   ").contains("blank"));
    assert!(error("a:b").contains("'a:b' cannot contain"));
    assert!(error("a#0").contains("'a#0' cannot contain"));
}

#[tokio::test]
async fn a_tag_is_only_there_once() {
    let session = GeyserSession::shared_for_test().await;
    let define = || define_xuid(&session).clientbound(unhandled).tag("filter");
    assert_eq!(define().register().unwrap(), "geyser_test:filter");
    let error = define().register().unwrap_err();
    assert_eq!(error.responsible(), Some("geyser_test"));
    assert!(error.to_string().contains("geyser_test:filter"), "{error}");
    // Another extension may use it, too
    assert_eq!(define().extension("other").register().unwrap(), "other:filter");
}

#[tokio::test]
async fn a_raw_java_packet_is_only_for_its_state() {
    let session = GeyserSession::shared_for_test().await;
    let connection = SessionConnection::new(session);
    let channel = NetworkChannel::raw_java::<Empty>("my_extension", ProtocolState::Configuration, 2);
    let error = connection.network().send(&channel, &Empty, MessageDirection::Serverbound, &[]).unwrap_err();
    assert_eq!(error.kind(), NetworkApiErrorKind::Dispatch);
    assert_eq!(error.responsible(), Some("my_extension"));
    let text = error.to_string();
    for part in ["CONFIGURATION", "GAME", "my_extension:java_raw_packet_configuration_2"] {
        assert!(text.contains(part), "{text}");
    }
}

#[tokio::test]
async fn a_missing_anchor_falls_back_to_the_priority() {
    let session = GeyserSession::shared_for_test().await;
    let calls = Counter::default();
    let builder = define_xuid(&session).clientbound(calls.handler(HandlerState::Unhandled));
    builder.before("other_extension:does-not-exist").register().unwrap();
    receive_xuid(&session);
    assert_eq!(calls.count(), 1);
}

#[tokio::test]
async fn a_failing_handler_is_blamed() {
    let error = dispatch(|_| Err("boom from extension code".into())).await;
    assert_eq!(error.kind(), NetworkApiErrorKind::Dispatch);
    assert_eq!(error.responsible(), Some("geyser_test"));
    assert_eq!(error.source().unwrap().to_string(), "boom from extension code");
    let text = error.to_string();
    for part in ["boom from extension code", "geyser_test:xuid", "geyser_test:XuidMessage#0", "clientbound"] {
        assert!(text.contains(part), "{text}");
    }

    let error = dispatch(|_| panic!("also {}", "boom")).await;
    assert!(error.to_string().contains("panicked with: also boom"), "{error}");
}

#[tokio::test]
async fn an_error_that_blames_somebody_stays_as_it_is() {
    let error =
        dispatch(|_| Err(NetworkApiError::dispatch(Some("downstream_extension"), "pre-wrapped failure").into()));
    let error = error.await;
    assert_eq!(error.responsible(), Some("downstream_extension"));
    assert_eq!(error.to_string(), "[Geyser Network API] pre-wrapped failure (source: 'downstream_extension')");
}

#[test]
fn nobody_is_blamed_without_a_source() {
    let error = NetworkApiError::registration(None, "anonymous failure");
    assert_eq!(error.to_string(), "[Geyser Network API] anonymous failure");
}

#[tokio::test]
async fn a_message_that_cant_be_read_blames_the_factory() {
    let session = GeyserSession::shared_for_test().await;
    define_xuid(&session).clientbound(unhandled).register().unwrap();
    let error = session.network().handle_custom_payload("geyser_test:xuid", &[9]).unwrap_err().to_string();
    assert!(error.contains("Decoding a clientbound message on channel 'geyser_test:xuid'"), "{error}");
    assert!(error.contains("message factory"), "{error}");
}

#[tokio::test]
async fn what_cant_be_sent_is_refused() {
    use bedrock_protocol_rs::packet::SetTimePacket;

    let session = GeyserSession::shared_for_test().await;
    let connection = SessionConnection::new(session.clone());
    let network = connection.network();
    let send = |channel: &NetworkChannel, direction| {
        network.send(channel, &Empty, direction, &[PacketFlag::Immediate]).unwrap_err().to_string()
    };
    use MessageDirection::{Clientbound, Serverbound};
    assert!(send(&xuid_channel(), Clientbound).contains("only support SERVERBOUND"));
    assert!(send(&xuid_channel(), Serverbound).contains("No message definition registered"));
    define_xuid(&session).clientbound(unhandled).register().unwrap();
    assert!(send(&xuid_channel(), Serverbound).contains("No suitable message definition"));

    assert!(send(&bedrock_channel::<SetTimePacket>("a"), Clientbound).contains("raw packet channel"));
    assert!(
        send(&NetworkChannel::raw_bedrock::<Empty>("a", 1023), Clientbound).contains("No Bedrock packet definition")
    );
    assert!(
        send(&NetworkChannel::raw_java::<Empty>("a", ProtocolState::Game, 999), Serverbound).contains("No Java packet")
    );
    // Nobody could read this
    assert!(send(&NetworkChannel::raw_bedrock::<Empty>("a", 1), Serverbound).contains("can't be read"));

    let typed = event(&session).define(&any_bedrock_channel("a"), |_| Ok(Empty));
    let error = typed.clientbound(|_| Ok(HandlerState::Unhandled)).register().unwrap_err().to_string();
    assert!(error.contains("define_packet"), "{error}");
}
