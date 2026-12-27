mod dispatch;
mod errors;
mod interception;
mod order;
mod session;
mod unused;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use geyserite_api::network::message::{
    ByteBufCodec, ByteBufMessageBuffer, HandlerResult, HandlerState, Message, MessageBuffer, MessageCodec, STRING,
};
use geyserite_api::{
    BoxError, DefineNetworkChannelsState, HandlerBuilder, NetworkChannel, SessionDefineNetworkChannelsEvent,
};

use super::session_network::define_event;
use crate::session::GeyserSession;

/// What an extension gets to register its handlers
fn event(session: &Arc<GeyserSession>) -> SessionDefineNetworkChannelsEvent {
    define_event(session, DefineNetworkChannelsState::LoggedIn)
}

struct XuidMessage {
    xuid: String,
}

impl XuidMessage {
    fn read(buffer: &mut ByteBufMessageBuffer) -> Result<Self, BoxError> {
        Ok(Self { xuid: buffer.read(&STRING)? })
    }
}

impl Message for XuidMessage {
    fn encode(&self, buffer: &mut ByteBufMessageBuffer) -> Result<(), BoxError> {
        buffer.write(&STRING, &self.xuid);
        Ok(())
    }
}

fn xuid_channel() -> NetworkChannel {
    NetworkChannel::of::<XuidMessage>("geyser_test", "xuid").unwrap()
}

fn define_xuid(session: &Arc<GeyserSession>) -> HandlerBuilder<XuidMessage> {
    event(session).define(&xuid_channel(), XuidMessage::read)
}

/// The bytes of a message with this xuid
fn payload(xuid: &str) -> Vec<u8> {
    let mut buffer = ByteBufCodec::INSTANCE.create_buffer();
    XuidMessage { xuid: xuid.into() }.encode(&mut buffer).unwrap();
    buffer.serialize()
}

fn receive_xuid(session: &GeyserSession) {
    session.network().handle_custom_payload("geyser_test:xuid", &payload("test-xuid")).unwrap();
}

#[derive(Clone, Default)]
struct Counter(Arc<AtomicUsize>);

impl Counter {
    /// A handler that counts its messages
    fn handler<M: 'static>(&self, result: HandlerState) -> impl Fn(&mut M) -> HandlerResult + Send + Sync + 'static {
        let count = self.0.clone();
        move |_| {
            count.fetch_add(1, Ordering::Relaxed);
            Ok(result)
        }
    }

    fn count(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }
}
