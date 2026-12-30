//! Where the packets of a session pass the handlers of extensions, and how extensions send
//!
//! Ported from: org/geysermc/geyser/network/GeyserNetwork.java (send, defineNetworkChannels)
//! Ported from: org/geysermc/geyser/session/UpstreamSession.java (sendPacket, sendPostStartGamePackets)
//! Ported from: org/geysermc/geyser/session/DownstreamSession.java (sendPacket)
//! Ported from: org/geysermc/geyser/network/GeyserJavaState.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/GeyserNetwork.java
//!
//! In Java, an exception of a handler reaches whoever sent the packet, mostly a translator that logs
//! it. Here it is logged where the packet is sent, unless an extension sent it, which gets the error.
//!
//! Java has no locks, so its handlers run while a packet is sent and can ask the session everything.
//! Here the sender may hold a lock that they need. So our packets wait for the end of the task that
//! sends them, and are handed over then. A task that waits for an answer before it ends has to use
//! [`GeyserSession::hand_over_at_once`].

use std::cell::RefCell;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::Arc;

use bedrock_protocol_rs::types::{VarIntRead, VarIntWrite};
use bytes::{Bytes, BytesMut};
use geyserite_api::network::message::{ByteBufCodec, MessageBuffer, MessageCodec};
use geyserite_api::{
    ChannelKind, DefineNetworkChannelsState, EventBus, HandlerDefinition, HandlerRegistry, JavaState, MessageDirection,
    Network, NetworkApiError, NetworkChannel, OutgoingMessage, PacketContext, PacketData, PacketFlag,
    SessionDefineNetworkChannelsEvent,
};
use geyserite_protocol_java::minecraft_codec::MINECRAFT_CODEC;
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::packets::serverbound::ServerboundCustomPayloadPacket;
use geyserite_protocol_java::{JavaProtocolError, MinecraftPacket, ProtocolState};

use super::geyser_network::{encode_error, guard, Outcome, OutgoingPacket};
use super::packet_access::{api_state, core_state};
use crate::geyser::Geyser;
use crate::network::{DownstreamSession, UpstreamSession};
use crate::privacy::runtime_detail;
use crate::session::geyser_session_adapter::{generic_reason, leave, DisconnectCause};
use crate::session::lifecycle::SessionConnection;
use crate::session::GeyserSession;
use crate::telemetry::EndReason;

thread_local! {
    /// What the handler that runs in this thread sent so far, and the id of its session
    static SENT_BY_HANDLER: RefCell<Option<(u64, Vec<OutgoingPacket>)>> = const { RefCell::new(None) };
}

/// Lets extensions register handlers for a session
pub(crate) fn define_network_channels(session: &Arc<GeyserSession>, state: DefineNetworkChannelsState) {
    if let Some(geyser) = Geyser::try_instance() {
        geyser.event_bus().fire(&mut define_event(session, state));
    }
}

pub(crate) fn define_event(
    session: &Arc<GeyserSession>,
    state: DefineNetworkChannelsState,
) -> SessionDefineNetworkChannelsEvent {
    let connection = Box::new(SessionConnection::new(session.clone()));
    SessionDefineNetworkChannelsEvent::new(connection, state, Arc::new(SessionHandlers(session.clone())))
}

struct SessionHandlers(Arc<GeyserSession>);

impl HandlerRegistry for SessionHandlers {
    fn register(&self, definition: HandlerDefinition) -> Result<String, NetworkApiError> {
        let name = self.0.network().register(definition);
        if self.0.is_closed() {
            self.0.forget_handlers();
        }
        name
    }
}

/// The text of a failure is of an extension, and may tell something about the player
pub(crate) fn log_failure(error: &NetworkApiError) {
    let source = error.responsible().unwrap_or("unknown");
    tracing::error!("A network handler or message of '{source}' failed: {}", runtime_detail(error));
}

fn bedrock_packet_bytes(packet: &PacketData) -> Bytes {
    let mut bytes = BytesMut::with_capacity(packet.data.len() + 2);
    bytes.write_unsigned_var_int(packet.id as u32);
    bytes.extend_from_slice(&packet.data);
    bytes.freeze()
}

impl GeyserSession {
    fn packet_context(&self, direction: MessageDirection, java_state: ProtocolState) -> PacketContext {
        let bedrock_protocol = self.upstream().read().codec_version();
        PacketContext { direction, java_state: api_state(java_state), bedrock_protocol }
    }

    /// Hands a packet with its id to the extensions before it is sent to the client. Gives the
    /// packet to send, or nothing if one of them handled it.
    ///
    /// Every packet comes here, so this does nothing without handlers.
    #[inline]
    pub(crate) fn before_bedrock_send(&self, packet: Bytes) -> Result<Option<Bytes>, NetworkApiError> {
        if self.network().has_packet_handlers() {
            self.hand_to_bedrock_handlers(packet)
        } else {
            Ok(Some(packet))
        }
    }

    fn hand_to_bedrock_handlers(&self, bytes: Bytes) -> Result<Option<Bytes>, NetworkApiError> {
        let mut data = bytes.clone();
        let Ok(id) = data.read_unsigned_var_int() else { return Ok(Some(bytes)) };
        let mut packet = PacketData { id: id as i32, data };
        // The state of the Java connection doesn't matter for Bedrock packets
        let context = self.packet_context(MessageDirection::Clientbound, ProtocolState::Game);
        Ok(match self.network().handle_packet(false, &mut packet, &context)? {
            Outcome::Handled => None,
            Outcome::Unchanged => Some(bytes),
            Outcome::Changed => Some(bedrock_packet_bytes(&packet)),
        })
    }

    /// Sends a packet to the client that is written already. Returns whether the connection is open.
    pub(crate) fn send_raw_packet(&self, packet_id: u32, data: &[u8]) -> bool {
        let packet = PacketData { id: packet_id as i32, data: Bytes::copy_from_slice(data) };
        self.send_written_packet(bedrock_packet_bytes(&packet))
    }

    /// The same for a packet that has its id in front, such as one that many players get
    pub(crate) fn send_written_packet(&self, packet: Bytes) -> bool {
        let id = packet.clone().read_unsigned_var_int().unwrap_or_default();
        let name = bedrock_protocol_rs::codec::packet_name(id).unwrap_or("Unknown");
        tracing::debug!("[P→C] ID={id} (0x{id:02X}) Name={name} Size={}", packet.len());
        self.send_packet_bytes(packet, UpstreamSession::send)
    }

    /// Sends a packet with its id to the client. Returns whether the connection is open.
    pub(crate) fn send_packet_bytes(&self, packet: Bytes, send: fn(&UpstreamSession, Bytes) -> bool) -> bool {
        if !self.network().has_packet_handlers() {
            return self.send_to_client(packet, send);
        }
        self.hand_over_soon(OutgoingPacket::ToClient(packet, send));
        !self.upstream().read().is_closed()
    }

    fn send_to_client(&self, packet: Bytes, send: fn(&UpstreamSession, Bytes) -> bool) -> bool {
        #[cfg(test)]
        self.sent_packets.lock().push(packet.clone());
        #[cfg(feature = "packet-capture")]
        if let Some(recorder) = self.packet_recorder() {
            let id = packet.clone().read_unsigned_var_int().unwrap_or_default();
            let name = bedrock_protocol_rs::codec::packet_name(id).unwrap_or("Unknown");
            recorder.record_bedrock_egress(id, name, self.debug_session_state_label(), &packet);
        }
        send(&self.upstream().read(), packet)
    }

    /// Hands a packet to the handlers as soon as nothing is locked anymore
    fn hand_over_soon(&self, packet: OutgoingPacket) {
        let packet = SENT_BY_HANDLER.with_borrow_mut(|sent| match sent {
            Some((session, packets)) if *session == self.session_id() => {
                packets.push(packet);
                None
            }
            _ => Some(packet),
        });
        let Some(packet) = packet else { return };
        // Every task hands over what it sent, and for others there is a task of its own
        if self.network().push_outgoing(packet) && !self.is_in_event_loop() {
            self.execute_in_event_loop(Self::hand_over_packets);
        }
    }

    /// Hands everything that waits to the handlers, and sends it. Nothing may be locked.
    ///
    /// For a handler that is what it sent itself so far. Otherwise only the event loop may do this, or
    /// packets could overtake each other, except when the session ends.
    pub(crate) fn hand_over_packets(&self) {
        if let Some(packets) = self.take_sent_by_handler() {
            return self.hand_over_all(packets);
        }
        // One by one, so that the others stay if a handler looks up a block and that is cancelled
        while let Some(packet) = self.network().next_outgoing() {
            self.hand_over_all([packet]);
        }
    }

    fn hand_over_all(&self, packets: impl IntoIterator<Item = OutgoingPacket>) {
        for packet in packets {
            if let Err(error) = self.hand_over(packet) {
                log_failure(&error);
            }
        }
    }

    /// What the handler sent that runs in this thread, or nothing if there is none
    fn take_sent_by_handler(&self) -> Option<Vec<OutgoingPacket>> {
        SENT_BY_HANDLER.with_borrow_mut(|sent| {
            let (session, packets) = sent.as_mut()?;
            (*session == self.session_id()).then(|| std::mem::take(packets))
        })
    }

    /// Runs the handlers of a packet. What they send comes before the packet, as in Java.
    fn run_handlers<T>(&self, handlers: impl FnOnce() -> T) -> T {
        let outer = SENT_BY_HANDLER.replace(Some((self.session_id(), Vec::new())));
        // They unwind if they look up a block and that is cancelled
        let result = catch_unwind(AssertUnwindSafe(handlers));
        let sent = SENT_BY_HANDLER.replace(outer);
        self.hand_over_all(sent.into_iter().flat_map(|(_, packets)| packets));
        result.unwrap_or_else(|cancellation| resume_unwind(cancellation))
    }

    /// Hands a packet for the Java server to the handlers, after everything that waits. Gives what is
    /// left to send, for a task that waits for the answer. Nothing may be locked that handlers need.
    pub(crate) fn hand_over_at_once<P: MinecraftPacket + 'static>(&self, packet: &P) -> Option<RawPacket> {
        let state = self.java_state()?;
        let packet = self.write_java_packet(state, packet)?;
        if self.network().has_packet_handlers() {
            self.hand_over_packets();
        }
        self.run_handlers(|| self.before_java_send(state, packet)).inspect_err(log_failure).ok()?
    }

    /// Hands a packet to the handlers, and sends it. Returns whether it was sent.
    fn hand_over(&self, packet: OutgoingPacket) -> Result<bool, NetworkApiError> {
        Ok(match packet {
            OutgoingPacket::ToClient(packet, send) => self
                .run_handlers(|| self.before_bedrock_send(packet))?
                .is_some_and(|packet| self.send_to_client(packet, send)),
            OutgoingPacket::ToServer(state, packet) => self
                .run_handlers(|| self.before_java_send(state, packet))?
                .is_some_and(|packet| self.send_in_state(state, &packet)),
        })
    }

    /// Sends a packet with an id of this state. If it is over by now, the server would take it for another packet.
    fn send_in_state(&self, state: ProtocolState, packet: &RawPacket) -> bool {
        self.in_java_state(|current| {
            let is_right = current.unwrap_or(ProtocolState::Handshake) == state;
            if !is_right {
                tracing::debug!("Not sending packet {:#x} of the state {state:?}, now it is {current:?}", packet.id);
            }
            is_right && self.send_to_server(packet)
        })
    }

    /// Sends the last packet of a state, and changes to the next one. It doesn't pass the handlers, as in Java: the
    /// server would wait forever for one that they keep. Only for the event loop.
    ///
    /// Ported from: `ClientListener.packetReceived`
    pub(crate) fn end_java_state<P: MinecraftPacket + 'static>(
        &self,
        downstream: &DownstreamSession,
        last: &P,
        next: ProtocolState,
    ) -> Result<(), JavaProtocolError> {
        loop {
            // Whatever waits for the handlers has the ids of the old state
            self.hand_over_packets();
            let sent = downstream.in_state(|_| {
                // Another thread was faster
                if self.network().has_outgoing() {
                    return None;
                }
                Some(downstream.send(last).inspect(|()| downstream.set_state_sync(next)))
            });
            if let Some(sent) = sent {
                return sent;
            }
        }
    }

    /// Sends a packet of an extension, which gets the errors of the handlers. It holds none of our
    /// locks, so nothing has to wait.
    fn hand_over_now(&self, packet: OutgoingPacket) -> Result<(), NetworkApiError> {
        match self.take_sent_by_handler() {
            Some(packets) => self.hand_over_all(packets),
            None if self.is_in_event_loop() => self.hand_over_packets(),
            // What waits belongs to the event loop
            None => {}
        }
        self.hand_over(packet).map(|_| ())
    }

    /// Queues a written packet for when the client knows the game, or sends it if it does
    pub(crate) fn queue_post_start_game_bytes(&self, packet: Bytes) {
        if self.is_closed() {
            return;
        }
        let not_queued = self.upstream().write().queue_post_start_game_packet(packet);
        if let Some(packet) = not_queued {
            self.send_packet_bytes(packet, UpstreamSession::send);
        } else if self.upstream().read().has_too_much_before_game() {
            self.telemetry().ends_because(EndReason::ServerError);
            self.disconnect("The server sent too much before the game started.");
            while self.upstream().write().next_post_start_game_packet().is_some() {}
        }
    }

    /// Sends everything that waited for the StartGame packet
    pub fn send_post_start_game_packets(&self) {
        // Handlers may send something themselves, so the connection isn't locked while they run
        loop {
            let next = self.upstream().write().next_post_start_game_packet();
            let Some(packet) = next else { return };
            self.send_packet_bytes(packet, UpstreamSession::send);
        }
    }

    /// Hands a packet of the client to the extensions. Gives nothing if it ends there.
    ///
    /// Ported from: `LoggingPacketHandler.handlePacket`
    #[inline]
    pub(crate) fn bedrock_packet_received(&self, id: u32, data: Bytes) -> Option<(u32, Bytes)> {
        if !self.network().has_packet_handlers() {
            return Some((id, data));
        }
        let mut packet = PacketData { id: id as i32, data };
        let context = self.packet_context(MessageDirection::Serverbound, ProtocolState::Game);
        match self.run_handlers(|| self.network().handle_packet(false, &mut packet, &context)) {
            Ok(Outcome::Handled) => None,
            Ok(_) => Some((packet.id as u32, packet.data)),
            Err(error) => {
                log_failure(&error);
                self.telemetry().ends_because(EndReason::Extension);
                self.disconnect("An internal error occurred!");
                None
            }
        }
    }

    /// Sends a packet to the Java server. Returns whether there is a connection.
    pub(crate) fn send_raw_java(&self, mut packet: RawPacket) -> bool {
        if let Some(origin) = self.origin() {
            origin.send(self, &mut packet);
        }
        if !self.network().has_packet_handlers() {
            return self.send_to_server(&packet);
        }
        let state = self.java_state().unwrap_or(ProtocolState::Handshake);
        self.hand_over_soon(OutgoingPacket::ToServer(state, packet));
        self.downstream().read().is_some()
    }

    /// Hands a packet for the Java server to the extensions. Gives the packet to send, or nothing if
    /// one of them handled it.
    #[inline]
    pub(super) fn before_java_send(
        &self,
        state: ProtocolState,
        mut packet: RawPacket,
    ) -> Result<Option<RawPacket>, NetworkApiError> {
        if !self.network().has_packet_handlers() {
            return Ok(Some(packet));
        }
        let goes_on = self.hand_to_java_handlers(&mut packet, MessageDirection::Serverbound, state)?;
        Ok(goes_on.then_some(packet))
    }

    /// Sends a packet that the handlers know already
    pub(crate) fn send_to_server(&self, packet: &RawPacket) -> bool {
        let downstream = self.downstream().read();
        let Some(downstream) = downstream.as_ref() else {
            tracing::debug!("Not sending packet {:#x}: there is no connection to a server", packet.id);
            #[cfg(test)]
            self.sent_java_packets.lock().push((packet.id, packet.data.clone()));
            return false;
        };
        downstream
            .send_packet(packet)
            .inspect_err(|error| tracing::warn!("Failed to send packet {:#x} to the Java server: {error}", packet.id))
            .is_ok()
    }

    /// Hands a packet of the Java server to the extensions. Gives nothing if it ends there.
    #[inline]
    pub(crate) fn java_packet_received(
        &self,
        downstream: &DownstreamSession,
        mut packet: RawPacket,
    ) -> Option<RawPacket> {
        if !self.network().has_packet_handlers() {
            return Some(packet);
        }
        let state = downstream.state_sync();
        match self.run_handlers(|| self.hand_to_java_handlers(&mut packet, MessageDirection::Clientbound, state)) {
            Ok(goes_on) => goes_on.then_some(packet),
            Err(error) => {
                log_failure(&error);
                self.telemetry().ends_because(EndReason::Extension);
                leave(self, downstream, &generic_reason(&error), Some(DisconnectCause::Other(error.to_string())));
                None
            }
        }
    }

    /// Returns whether the packet goes on
    fn hand_to_java_handlers(
        &self,
        packet: &mut RawPacket,
        direction: MessageDirection,
        state: ProtocolState,
    ) -> Result<bool, NetworkApiError> {
        let mut data = PacketData { id: packet.id, data: packet.data.clone() };
        let outcome = self.network().handle_packet(true, &mut data, &self.packet_context(direction, state))?;
        (packet.id, packet.data) = (data.id, data.data);
        Ok(outcome != Outcome::Handled)
    }

    /// Tells the Java server which plugin messages the extensions want to get
    ///
    /// Ported from: `JavaLoginTranslator.translate`
    pub(crate) fn register_plugin_channels(&self) {
        let channels = self.network().registered_channels();
        let channels = channels.iter().filter(|channel| !channel.is_packet());
        let channels: Vec<_> = channels.map(|channel| channel.identifier().to_string()).collect();
        if !channels.is_empty() {
            self.send_downstream_plugin_message("minecraft:register", channels.join("\0").as_bytes());
        }
    }

    /// Sends a packet of an extension, or handles it as if it was received
    fn send_from_extension(
        &self,
        java: bool,
        packet: PacketData,
        context: &PacketContext,
        flags: &[PacketFlag],
    ) -> Result<(), NetworkApiError> {
        match (java, context.direction) {
            (false, MessageDirection::Clientbound) => {
                let immediately = flags.contains(&PacketFlag::Immediate);
                let send = if immediately { UpstreamSession::send_alone } else { UpstreamSession::send };
                self.hand_over_now(OutgoingPacket::ToClient(bedrock_packet_bytes(&packet), send))?;
            }
            (false, MessageDirection::Serverbound) => self.network().push_from_client(packet),
            (true, MessageDirection::Clientbound) => {
                let state = core_state(context.java_state);
                self.network().push_from_server(state, RawPacket::new(packet.id, packet.data));
            }
            (true, MessageDirection::Serverbound) => {
                // It was written for this state, which may be over by now
                let state = core_state(context.java_state);
                self.hand_over_now(OutgoingPacket::ToServer(state, RawPacket::new(packet.id, packet.data)))?;
            }
        }
        Ok(())
    }

    /// Whether the connection has a packet with the id of a raw channel at the moment
    fn check_raw_packet(
        &self,
        channel: &NetworkChannel,
        packet: &PacketData,
        context: &PacketContext,
    ) -> Result<(), String> {
        let (id, name) = (packet.id, channel.identifier());
        let ChannelKind::RawPacket { state, .. } = channel.kind() else { return Ok(()) };
        if let Some(state) = state {
            if *state != context.java_state {
                return Err(format!(
                    "Raw Java packet channel '{name}' is for the {state} protocol state, but the connection is in {} for \
                     {} packets.",
                    context.java_state, context.direction
                ));
            }
            let packets = MINECRAFT_CODEC.get_registry(core_state(*state));
            let is_known = packets.is_some_and(|packets| match context.direction {
                MessageDirection::Clientbound => packets.get_clientbound_definition(id).is_some(),
                MessageDirection::Serverbound => packets.get_serverbound_definition(id).is_some(),
            });
            return if is_known {
                Ok(())
            } else {
                Err(format!(
                    "No Java packet definition found for packet ID {id} (channel '{name}'). Check the packet ID supplied \
                     to NetworkChannel::raw_java(...) against the current Java protocol."
                ))
            };
        }
        let codec = bedrock_protocol_rs::codec::codec(context.bedrock_protocol);
        let Some(codec) = codec.filter(|codec| codec.definition(id as u32).is_some()) else {
            return Err(format!(
                "No Bedrock packet definition found for packet ID {id} (channel '{name}'). Check the packet ID supplied \
                 to NetworkChannel::raw_bedrock(...) against the active Bedrock codec."
            ));
        };
        // Clients read the packet themselves, but the ones of the client are for us
        if context.direction == MessageDirection::Serverbound {
            codec
                .try_decode(&mut packet.data.clone(), id as u32)
                .map_err(|error| format!("The Bedrock packet of channel '{name}' can't be read: {error}"))?;
        }
        Ok(())
    }

    fn send_plugin_message_of_extension(&self, channel: &str, data: Vec<u8>) -> Result<(), NetworkApiError> {
        let state = self.java_state().unwrap_or(ProtocolState::Handshake);
        let packets = MINECRAFT_CODEC.get_registry(state);
        let Some(id) = packets
            .and_then(geyserite_protocol_java::PacketRegistry::get_serverbound_id::<ServerboundCustomPayloadPacket>)
        else {
            return Err(NetworkApiError::dispatch(
                channel.split(':').next(),
                format!("Channel '{channel}' can't be used in the {} protocol state", api_state(state)),
            ));
        };
        let mut bytes = BytesMut::new();
        ServerboundCustomPayloadPacket::new(channel.to_owned(), data).serialize(&mut bytes);
        self.hand_over_now(OutgoingPacket::ToServer(state, RawPacket::new(id, bytes.freeze())))
    }
}

impl Network for SessionConnection {
    fn java_state(&self) -> JavaState {
        let state = api_state(self.session().java_state().unwrap_or(ProtocolState::Handshake));
        JavaState { inbound: state, outbound: state }
    }

    fn registered_channels(&self) -> Vec<NetworkChannel> {
        self.session().network().registered_channels()
    }

    /// Ported from: `GeyserNetwork.send`
    fn send_outgoing(
        &self,
        channel: &NetworkChannel,
        message: OutgoingMessage<'_>,
        direction: MessageDirection,
        flags: &[PacketFlag],
    ) -> Result<(), NetworkApiError> {
        let session = self.session();
        let state = session.java_state().unwrap_or(ProtocolState::Handshake);
        let context = session.packet_context(direction, state);
        let refuse = |message: String| NetworkApiError::dispatch(channel.source(), message);
        let name = channel.identifier();

        match (channel.kind(), message) {
            (ChannelKind::Packet { access, java }, OutgoingMessage::Packet(packet)) => {
                let packet = guard(|| access.write(packet, &context))
                    .map_err(|cause| encode_error(channel, channel.source(), &channel.message_type().to_string(), cause))?;
                session.send_from_extension(*java, packet, &context, flags)
            }
            (ChannelKind::RawPacket { java, packet_id, .. }, OutgoingMessage::Message { message_type, encode, .. }) => {
                let codec = if *java { ByteBufCodec::INSTANCE } else { ByteBufCodec::INSTANCE_LE };
                let mut buffer = codec.create_buffer();
                guard(|| encode(&mut buffer))
                    .map_err(|cause| encode_error(channel, channel.source(), &message_type.to_string(), cause))?;
                let packet = PacketData { id: *packet_id, data: buffer.serialize().into() };
                session.check_raw_packet(channel, &packet, &context).map_err(refuse)?;
                session.send_from_extension(*java, packet, &context, flags)
            }
            (ChannelKind::Plugin, OutgoingMessage::Message { message_type, message, .. }) => {
                if direction != MessageDirection::Serverbound {
                    return Err(refuse(
                        "Non-packet network channels only support SERVERBOUND sending (custom payload to the Java server)".into(),
                    ));
                }
                if session.is_closed() {
                    // The channels are gone as well. In Java a message to nobody is no error either.
                    return Ok(());
                }
                let data = session.network().encode_message(channel, message, &message_type.to_string())?;
                session.send_plugin_message_of_extension(&name.to_string(), data)
            }
            (_, OutgoingMessage::Message { .. }) => Err(refuse(format!(
                "A message may only be sent over a raw packet channel, but channel '{name}' is for a type of packet. Use \
                 send_packet(...) with the packet, or a raw packet channel instead."
            ))),
            (_, OutgoingMessage::Packet(_)) => {
                Err(refuse(format!("Channel '{name}' is for no type of packet. Use send(...) with a message.")))
            }
        }
    }
}
