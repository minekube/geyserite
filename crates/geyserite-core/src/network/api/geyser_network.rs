//! Hands plugin messages and packets to the handlers of extensions
//!
//! Ported from: org/geysermc/geyser/network/GeyserNetwork.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/GeyserNetwork.java
//!
//! Handlers may send something or register others, so no lock is held while they run.

use std::any::{Any, TypeId};
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet, VecDeque};
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use bytes::Bytes;
use geyserite_api::network::message::HandlerState;
use geyserite_api::{
    BoxError, ChannelKind, HandlerDefinition, MessageDirection, NetworkApiError, NetworkChannel, PacketAccess,
    PacketContext, PacketData,
};
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::ProtocolState;
use parking_lot::{Mutex, RwLock};
use tokio::sync::Notify;

use super::pipeline::{order, Handler};
use crate::erosion::ErosionCancellation;
use crate::network::UpstreamSession;

/// What the handlers did with a packet
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// It ends here
    Handled,
    Unchanged,
    Changed,
}

/// The handlers for the connections of one player
#[derive(Default)]
pub struct GeyserNetwork {
    /// Every packet looks at this, and only at this as long as no extension handles packets
    has_packet_handlers: AtomicBool,
    registrations: RwLock<Registrations>,
    /// Packets of us that are on their way to the handlers
    outgoing: Mutex<VecDeque<OutgoingPacket>>,
    /// Packets of extensions that are handled as if the client sent them
    from_client: Injected<PacketData>,
    /// Packets of extensions that are handled as if the Java server sent them in this state
    from_server: Injected<(ProtocolState, RawPacket)>,
}

/// A packet for one of the sides, with everything that is needed to send it
pub(super) enum OutgoingPacket {
    ToClient(Bytes, fn(&UpstreamSession, Bytes) -> bool),
    /// With the state of the connection when it was sent
    ToServer(ProtocolState, RawPacket),
}

/// Packets that wait for the task that handles the received ones
struct Injected<T> {
    packets: Mutex<VecDeque<T>>,
    added: Notify,
}

impl<T> Default for Injected<T> {
    fn default() -> Self {
        Self { packets: Mutex::default(), added: Notify::new() }
    }
}

impl<T> Injected<T> {
    fn push(&self, packet: T) {
        self.packets.lock().push_back(packet);
        self.added.notify_one();
    }

    /// Waits for the next packet. Nothing is lost if the caller stops to wait.
    async fn next(&self) -> T {
        loop {
            let packet = self.packets.lock().pop_front();
            if let Some(packet) = packet {
                return packet;
            }
            self.added.notified().await;
        }
    }
}

type Ordered = Arc<[Arc<Handler>]>;

#[derive(Default)]
struct Registrations {
    channels: Vec<Registered>,
    /// The channels for packets, typed ones first: they can't see what raw ones modified
    packet_channels: Arc<[NetworkChannel]>,
    reported_anchors: HashSet<String>,
}

struct Registered {
    channel: NetworkChannel,
    handlers: Vec<Arc<Handler>>,
    /// Both directions, each ordered once it is needed. So anchors resolve once every extension has
    /// registered, whatever order their listeners ran in.
    ordered: [Option<Ordered>; 2],
}

impl GeyserNetwork {
    /// Whether packets have to go through [`handle_packet`](Self::handle_packet)
    #[inline]
    pub fn has_packet_handlers(&self) -> bool {
        self.has_packet_handlers.load(Ordering::Acquire)
    }

    pub fn registered_channels(&self) -> Vec<NetworkChannel> {
        self.registrations.read().channels.iter().map(|registered| registered.channel.clone()).collect()
    }

    /// Forgets all handlers. One that runs at the moment comes to its end.
    pub(crate) fn clear(&self) {
        self.has_packet_handlers.store(false, Ordering::Release);
        // They may do something when they are dropped, so not while this is locked
        let registrations = std::mem::take(&mut *self.registrations.write());
        drop(registrations);
        self.outgoing.lock().clear();
        self.from_client.packets.lock().clear();
        self.from_server.packets.lock().clear();
    }

    /// Keeps everybody else from the registrations
    #[cfg(test)]
    pub(super) fn lock_for_test(&self) -> impl Sized + '_ {
        self.registrations.write()
    }

    /// Lets a packet wait for the handlers. Returns whether it is the only one.
    pub(super) fn push_outgoing(&self, packet: OutgoingPacket) -> bool {
        let mut outgoing = self.outgoing.lock();
        outgoing.push_back(packet);
        outgoing.len() == 1
    }

    pub(super) fn next_outgoing(&self) -> Option<OutgoingPacket> {
        self.outgoing.lock().pop_front()
    }

    pub(crate) fn has_outgoing(&self) -> bool {
        !self.outgoing.lock().is_empty()
    }

    pub(super) fn push_from_client(&self, packet: PacketData) {
        self.from_client.push(packet);
    }

    pub(super) fn push_from_server(&self, state: ProtocolState, packet: RawPacket) {
        self.from_server.push((state, packet));
    }

    /// Waits for a packet that an extension sends in place of the client
    pub(crate) async fn next_from_client(&self) -> (u32, Bytes) {
        let packet = self.from_client.next().await;
        (packet.id as u32, packet.data)
    }

    /// Waits for a packet that an extension sends in place of the Java server, and the state it is for
    pub(crate) async fn next_from_server(&self) -> (ProtocolState, RawPacket) {
        self.from_server.next().await
    }

    /// Adds a handler and gives back its name
    ///
    /// Ported from: `GeyserNetwork.onRegister`
    pub fn register(&self, definition: HandlerDefinition) -> Result<String, NetworkApiError> {
        let HandlerDefinition { channel, format, clientbound, serverbound, extension, tag, before, after } = definition;
        let source = extension.or_else(|| channel.source().map(str::to_owned));
        let namespace = source.clone().unwrap_or_else(|| "unknown".to_owned());
        let qualify = |anchor: String| if anchor.contains(':') { anchor } else { format!("{namespace}:{anchor}") };

        let registrations = &mut *self.registrations.write();
        let index = registrations.channels.iter().position(|registered| registered.channel == channel);
        let index = index.unwrap_or_else(|| {
            let registered = Registered { channel: channel.clone(), handlers: Vec::new(), ordered: [None, None] };
            registrations.channels.push(registered);
            registrations.channels.len() - 1
        });
        let registered = &mut registrations.channels[index];
        let is_taken = |name: &str| registered.handlers.iter().any(|handler| handler.name == name);

        let name = match tag {
            Some(tag) => {
                let name = format!("{namespace}:{tag}");
                if is_taken(&name) {
                    return Err(NetworkApiError::registration(
                        source.as_deref(),
                        format!(
                            "A handler named '{name}' is already registered for channel '{}'. Tags must be unique \
                             among your handlers on a pipeline.",
                            channel.identifier()
                        ),
                    ));
                }
                name
            }
            // Netty-style generated name
            None => (0..)
                .map(|index| format!("{namespace}:{}#{index}", channel.message_type().simple_name()))
                .find(|name| !is_taken(name))
                .expect("there are only so many handlers"),
        };
        registered.handlers.push(Arc::new(Handler {
            channel: channel.clone(),
            format,
            clientbound,
            serverbound,
            source,
            name: name.clone(),
            before: before.map(qualify),
            after: after.map(qualify),
        }));
        registered.ordered = [None, None];

        if channel.is_packet() && !registrations.packet_channels.contains(&channel) {
            let mut channels = registrations.packet_channels.to_vec();
            channels.push(channel);
            channels.sort_by_key(|channel| matches!(channel.kind(), ChannelKind::RawPacket { .. }));
            registrations.packet_channels = channels.into();
            self.has_packet_handlers.store(true, Ordering::Release);
        }
        Ok(name)
    }

    fn ordered(&self, channel: &NetworkChannel, direction: MessageDirection) -> Ordered {
        let index = direction as usize;
        let find = |channels: &[Registered]| channels.iter().position(|registered| registered.channel == *channel);
        {
            let registrations = self.registrations.read();
            let Some(registered) = find(&registrations.channels) else { return Arc::default() };
            if let Some(ordered) = &registrations.channels[registered].ordered[index] {
                return ordered.clone();
            }
        }
        let Registrations { channels, reported_anchors, .. } = &mut *self.registrations.write();
        let Some(registered) = find(channels) else { return Arc::default() };
        let Registered { channel, handlers, ordered } = &mut channels[registered];
        ordered[index].get_or_insert_with(|| order(channel, handlers, direction, reported_anchors)).clone()
    }

    /// Hands a packet to everybody who wants it
    ///
    /// Ported from: `GeyserNetwork.handleBedrockPacket` and `handleJavaPacket`
    pub(crate) fn handle_packet(
        &self,
        java: bool,
        packet: &mut PacketData,
        context: &PacketContext,
    ) -> Result<Outcome, NetworkApiError> {
        let mut outcome = Outcome::Unchanged;
        let channels = self.registrations.read().packet_channels.clone();
        for channel in channels.iter().filter(|channel| channel.is_java() == java) {
            let result = match channel.kind() {
                ChannelKind::Packet { access, .. } if access.matches(packet.id, context) => {
                    self.dispatch_packet(channel, &**access, packet, context)?
                }
                ChannelKind::RawPacket { packet_id, state, .. }
                    if *packet_id == packet.id && state.is_none_or(|state| state == context.java_state) =>
                {
                    self.dispatch(channel, context.direction, &mut packet.data)?
                }
                _ => continue,
            };
            match result {
                Outcome::Handled => return Ok(Outcome::Handled),
                Outcome::Changed => outcome = Outcome::Changed,
                Outcome::Unchanged => {}
            }
        }
        Ok(outcome)
    }

    /// Hands a plugin message of the server to the extensions
    pub fn handle_custom_payload(&self, identifier: &str, data: &[u8]) -> Result<(), NetworkApiError> {
        let is_meant = |channel: &NetworkChannel| {
            !channel.is_packet()
                && identifier.split_once(':') == Some((channel.identifier().namespace(), channel.identifier().path()))
        };
        let channel = {
            let registrations = self.registrations.read();
            registrations
                .channels
                .iter()
                .map(|registered| &registered.channel)
                .find(|channel| is_meant(channel))
                .cloned()
        };
        let Some(channel) = channel else {
            tracing::debug!("Received a custom payload for an unregistered channel: {identifier}");
            return Ok(());
        };
        self.dispatch(&channel, MessageDirection::Clientbound, &mut Bytes::copy_from_slice(data)).map(|_| ())
    }

    /// Writes a plugin message the way the channel was registered for this type of message
    ///
    /// Ported from: `GeyserNetwork.findMessageDefinition`, `encode`
    pub(super) fn encode_message(
        &self,
        channel: &NetworkChannel,
        message: &dyn Any,
        name: &str,
    ) -> Result<Vec<u8>, NetworkApiError> {
        let handlers = {
            let registrations = self.registrations.read();
            let registered = registrations.channels.iter().find(|registered| registered.channel == *channel);
            registered.map(|registered| registered.handlers.clone()).ok_or_else(|| {
                NetworkApiError::dispatch(
                    channel.source(),
                    format!("No message definition registered for channel: {}", channel.identifier()),
                )
            })?
        };
        let format = handlers
            .iter()
            .filter_map(|handler| handler.format.as_ref())
            .find(|format| format.message_type.id() == message.type_id())
            .ok_or_else(|| {
                let channel_name = channel.identifier();
                NetworkApiError::dispatch(
                    channel.source(),
                    format!(
                        "No suitable message definition found for channel: {channel_name} and message type: {name}"
                    ),
                )
            })?;
        guard(|| (format.encode)(message)).map_err(|cause| encode_error(channel, channel.source(), name, cause))
    }

    /// Runs the handlers of a typed channel. They share one packet, so everybody sees the changes.
    fn dispatch_packet(
        &self,
        channel: &NetworkChannel,
        access: &dyn PacketAccess,
        packet: &mut PacketData,
        context: &PacketContext,
    ) -> Result<Outcome, NetworkApiError> {
        let mut message = match access.read(packet, context) {
            Ok(message) => message,
            // Whoever gets it next decides what to do with it
            Err(error) => {
                tracing::debug!(
                    "Can't read a {} packet for channel '{}': {error}",
                    context.direction,
                    channel.identifier()
                );
                return Ok(Outcome::Unchanged);
            }
        };
        for handler in self.ordered(channel, context.direction).iter() {
            if call(handler, context.direction, &mut *message)? == Some(HandlerState::Handled) {
                return Ok(Outcome::Handled);
            }
        }
        let changed = access
            .write_changed(&*message, context)
            .map_err(|cause| encode_error(channel, channel.source(), &channel.message_type().to_string(), cause))?;
        Ok(match changed {
            Some(changed) => {
                *packet = changed;
                Outcome::Changed
            }
            None => Outcome::Unchanged,
        })
    }

    /// Runs the handlers of a channel whose messages are read by the extensions. Each message type
    /// is decoded once and shared, so handlers of one type see each other's changes.
    fn dispatch(
        &self,
        channel: &NetworkChannel,
        direction: MessageDirection,
        data: &mut Bytes,
    ) -> Result<Outcome, NetworkApiError> {
        let mut outcome = Outcome::Unchanged;
        let mut decoded: HashMap<TypeId, Box<dyn Any + Send>> = HashMap::new();
        for handler in self.ordered(channel, direction).iter() {
            let Some(format) = handler.format.as_ref().filter(|_| handler.side(direction).is_some()) else { continue };
            let message = match decoded.entry(format.message_type.id()) {
                Entry::Occupied(message) => message.into_mut(),
                Entry::Vacant(entry) => entry.insert(guard(|| (format.decode)(data)).map_err(|cause| {
                    let message = format!(
                        "Decoding a {direction} message on channel '{}' for handler '{}' failed: {cause}. This is a bug \
                         in the message factory.",
                        handler.channel.identifier(),
                        handler.name
                    );
                    NetworkApiError::caused_by(handler.source.as_deref(), message, cause)
                })?),
            };
            match call(handler, direction, &mut **message)? {
                Some(HandlerState::Handled) => return Ok(Outcome::Handled),
                // There is nobody else who a changed plugin message goes to
                Some(HandlerState::Modified) if channel.is_packet() => {
                    let changed = guard(|| (format.encode)(&**message)).map_err(|cause| {
                        encode_error(channel, handler.source.as_deref(), &format.message_type.to_string(), cause)
                    })?;
                    *data = changed.into();
                    outcome = Outcome::Changed;
                    decoded.clear(); // The next handlers get the changed message
                }
                _ => {}
            }
        }
        Ok(outcome)
    }
}

/// Runs a handler, if it is for this direction
fn call(
    handler: &Handler,
    direction: MessageDirection,
    message: &mut (dyn Any + Send),
) -> Result<Option<HandlerState>, NetworkApiError> {
    let Some((_, function)) = handler.side(direction) else { return Ok(None) };
    guard(|| function(message)).map(Some).map_err(|cause| {
        let message = format!(
            "Handler '{}' for channel '{}' failed while dispatching a {direction} {}: {cause}. This is a bug in the \
             handler.",
            handler.name,
            handler.channel.identifier(),
            handler.channel.message_type()
        );
        NetworkApiError::caused_by(handler.source.as_deref(), message, cause)
    })
}

pub(super) fn encode_error(
    channel: &NetworkChannel,
    source: Option<&str>,
    message_type: &str,
    cause: BoxError,
) -> NetworkApiError {
    let message = format!(
        "Encoding {message_type} failed on channel '{}': {cause}. This is a bug in the message implementation.",
        channel.identifier()
    );
    NetworkApiError::caused_by(source, message, cause)
}

/// Runs code of an extension. Its panics become errors, so that they end up with its name in the log.
pub(super) fn guard<T>(code: impl FnOnce() -> Result<T, BoxError>) -> Result<T, BoxError> {
    catch_unwind(AssertUnwindSafe(code)).unwrap_or_else(|panic| {
        if panic.is::<ErosionCancellation>() {
            resume_unwind(panic); // The task that looked up a block is cancelled, which is no failure
        }
        let text = panic.downcast_ref::<String>().map(String::as_str);
        let text = text.or_else(|| panic.downcast_ref::<&str>().copied()).unwrap_or("no reason given");
        Err(format!("panicked with: {text}").into())
    })
}
