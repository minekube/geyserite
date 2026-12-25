//! Event called when extensions can register handlers for the network of a player
//!
//! Ported from: org/geysermc/geyser/api/event/bedrock/SessionDefineNetworkChannelsEvent.java
//! Ported from: org/geysermc/geyser/network/NetworkDefinitionBuilder.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/bedrock/SessionDefineNetworkChannelsEvent.java

use std::any::Any;
use std::marker::PhantomData;
use std::sync::Arc;

use crate::connection::GeyserConnection;
use crate::network::message::{
    ByteBufCodec, ByteBufMessageBuffer, HandlerResult, Message, MessageBuffer, MessageCodec, MessageFactory,
    MessagePriority, PacketMessage,
};
use crate::network::{
    BoxError, ChannelKind, MessageDirection, MessageType, NetworkApiError, NetworkChannel, PacketChannel,
};
use crate::Event;

/// How far a connection is when handlers can be registered
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DefineNetworkChannelsState {
    /// A client connected and nothing is known about it yet. Only for developer tools like packet
    /// loggers, and proxies that nobody can reach from the internet.
    Created,
    /// The login of the client was read, so it has a protocol version. Java and authentication
    /// information is missing.
    Initialized,
    /// The client is authenticated, and is about to connect to the Java server
    Authenticated,
    /// The player logged into the Java server. This is the last chance to register, and everything
    /// is known about the client.
    LoggedIn,
}

/// Called several times while a player connects, each time with another [`state`](Self::state), so
/// check it before you register.
///
/// Prefer [`DefineNetworkChannelsState::LoggedIn`]. Before that, handlers also get messages from
/// clients that nobody checked yet.
pub struct SessionDefineNetworkChannelsEvent {
    connection: Box<dyn GeyserConnection>,
    state: DefineNetworkChannelsState,
    registry: Arc<dyn HandlerRegistry>,
}

impl SessionDefineNetworkChannelsEvent {
    pub fn new(
        connection: Box<dyn GeyserConnection>,
        state: DefineNetworkChannelsState,
        registry: Arc<dyn HandlerRegistry>,
    ) -> Self {
        Self { connection, state, registry }
    }

    pub fn connection(&self) -> &dyn GeyserConnection {
        &*self.connection
    }

    pub fn state(&self) -> DefineNetworkChannelsState {
        self.state
    }

    /// Registers handlers for plugin messages, or for packets that the extension reads itself. The
    /// factory reads a message as the edition of the channel writes it.
    pub fn define<M: Message>(
        &self,
        channel: &NetworkChannel,
        factory: impl MessageFactory<ByteBufMessageBuffer, M>,
    ) -> HandlerBuilder<M> {
        let codec = if channel.is_java() { ByteBufCodec::INSTANCE } else { ByteBufCodec::INSTANCE_LE };
        self.define_with_codec(channel, codec, factory)
    }

    /// Like [`define`](Self::define), with a codec of the extension
    pub fn define_with_codec<B: MessageBuffer, M: Message<B>>(
        &self,
        channel: &NetworkChannel,
        codec: impl MessageCodec<B>,
        factory: impl MessageFactory<B, M>,
    ) -> HandlerBuilder<M> {
        let codec = Arc::new(codec);
        let encoder = codec.clone();
        let format = MessageFormat {
            message_type: MessageType::of::<M>(),
            decode: Box::new(move |data| Ok(Box::new(factory(&mut codec.create_buffer_of(data))?))),
            encode: Box::new(move |message| {
                let message = message.downcast_ref::<M>().ok_or("the message is of another type")?;
                let mut buffer = encoder.create_buffer();
                message.encode(&mut buffer)?;
                Ok(buffer.serialize())
            }),
        };
        HandlerBuilder::new(self.registry.clone(), channel.clone(), Some(format))
    }

    /// Registers handlers that get the packet itself
    pub fn define_packet<P: Send + 'static>(&self, channel: &PacketChannel<P>) -> HandlerBuilder<PacketMessage<P>> {
        HandlerBuilder::new(self.registry.clone(), NetworkChannel::clone(channel), None)
    }
}

impl Event for SessionDefineNetworkChannelsEvent {}

/// Where finished registrations go
pub trait HandlerRegistry: Send + Sync {
    /// Gives back the name of the handler
    fn register(&self, definition: HandlerDefinition) -> Result<String, NetworkApiError>;
}

/// Gets a message, or the [`PacketMessage`] of a packet channel
pub type ErasedHandler = Arc<dyn Fn(&mut dyn Any) -> HandlerResult + Send + Sync>;

type Decode = Box<dyn Fn(&[u8]) -> Result<Box<dyn Any + Send>, BoxError> + Send + Sync>;
type Encode = Box<dyn Fn(&dyn Any) -> Result<Vec<u8>, BoxError> + Send + Sync>;

/// How the messages of a registration are read and written
pub struct MessageFormat {
    pub message_type: MessageType,
    pub decode: Decode,
    pub encode: Encode,
}

/// A finished registration
pub struct HandlerDefinition {
    pub channel: NetworkChannel,
    /// Missing for a [`PacketChannel`], which knows it itself
    pub format: Option<MessageFormat>,
    pub clientbound: Option<(MessagePriority, ErasedHandler)>,
    pub serverbound: Option<(MessagePriority, ErasedHandler)>,
    pub extension: Option<String>,
    pub tag: Option<String>,
    pub before: Option<String>,
    pub after: Option<String>,
}

/// Attaches handlers to a channel. Nothing happens before [`register`](Self::register), which only
/// works once:
///
/// ```compile_fail,E0382
/// # use geyserite_api::{network::message::PacketMessage, HandlerBuilder};
/// fn twice(builder: HandlerBuilder<PacketMessage<i32>>) {
///     builder.register();
///     builder.register();
/// }
/// ```
///
/// All handlers for the same traffic share one pipeline, whichever extension they are from. They run
/// by priority, unless [`before`](Self::before) or [`after`](Self::after) places them.
#[must_use = "handlers only run after register()"]
pub struct HandlerBuilder<M> {
    registry: Arc<dyn HandlerRegistry>,
    definition: HandlerDefinition,
    bidirectional: bool,
    sided: bool,
    message: PhantomData<fn(M)>,
}

impl<M: 'static> HandlerBuilder<M> {
    fn new(registry: Arc<dyn HandlerRegistry>, channel: NetworkChannel, format: Option<MessageFormat>) -> Self {
        let definition = HandlerDefinition {
            channel,
            format,
            clientbound: None,
            serverbound: None,
            extension: None,
            tag: None,
            before: None,
            after: None,
        };
        Self { registry, definition, bidirectional: false, sided: false, message: PhantomData }
    }

    /// Handles messages to the client
    pub fn clientbound(self, handler: impl Fn(&mut M) -> HandlerResult + Send + Sync + 'static) -> Self {
        self.clientbound_at(MessagePriority::Normal, handler)
    }

    pub fn clientbound_at(
        mut self,
        priority: MessagePriority,
        handler: impl Fn(&mut M) -> HandlerResult + Send + Sync + 'static,
    ) -> Self {
        self.sided = true;
        self.definition.clientbound = Some((priority, erase(handler)));
        self
    }

    /// Handles messages to the server
    pub fn serverbound(self, handler: impl Fn(&mut M) -> HandlerResult + Send + Sync + 'static) -> Self {
        self.serverbound_at(MessagePriority::Normal, handler)
    }

    pub fn serverbound_at(
        mut self,
        priority: MessagePriority,
        handler: impl Fn(&mut M) -> HandlerResult + Send + Sync + 'static,
    ) -> Self {
        self.sided = true;
        self.definition.serverbound = Some((priority, erase(handler)));
        self
    }

    /// Handles messages in both directions
    pub fn bidirectional(
        self,
        handler: impl Fn(&mut M, MessageDirection) -> HandlerResult + Send + Sync + 'static,
    ) -> Self {
        self.bidirectional_at(MessagePriority::Normal, handler)
    }

    pub fn bidirectional_at(
        mut self,
        priority: MessagePriority,
        handler: impl Fn(&mut M, MessageDirection) -> HandlerResult + Send + Sync + 'static,
    ) -> Self {
        self.bidirectional = true;
        let handler = Arc::new(handler);
        let other = handler.clone();
        self.definition.clientbound =
            Some((priority, erase(move |message| handler(message, MessageDirection::Clientbound))));
        self.definition.serverbound =
            Some((priority, erase(move |message| other(message, MessageDirection::Serverbound))));
        self
    }

    /// The id of the extension that registers, for the names of its handlers and for error messages.
    /// Without it that is the namespace of the channel, which is wrong for the channel of a plugin.
    pub fn extension(mut self, id: impl Into<String>) -> Self {
        self.definition.extension = Some(id.into());
        self
    }

    /// Names this handler, so that others can be placed before or after it. The name gets the
    /// extension id in front: `myextension:filter`. Without a tag it is something like
    /// `myextension:TextPacket#0`, which changes when the extension registers more handlers.
    pub fn tag(mut self, tag: impl Into<String>) -> Self {
        self.definition.tag = Some(tag.into());
        self
    }

    /// Places this handler before another: `filter` for an own one, `otherextension:filter` for one
    /// of somebody else, or `otherextension:*` for all of theirs. The other one can also be
    /// registered later. If it never is, the priority decides.
    pub fn before(mut self, name: impl Into<String>) -> Self {
        self.definition.before = Some(name.into());
        self
    }

    /// Places this handler after another. The names are the same as in [`before`](Self::before).
    pub fn after(mut self, name: impl Into<String>) -> Self {
        self.definition.after = Some(name.into());
        self
    }

    /// Finishes the registration and gives back the name of the handler
    pub fn register(self) -> Result<String, NetworkApiError> {
        self.check().map_err(|message| NetworkApiError::registration(None, message))?;
        self.registry.register(self.definition)
    }

    fn check(&self) -> Result<(), String> {
        let definition = &self.definition;
        if self.bidirectional && self.sided {
            return Err("Cannot mix bidirectional() with clientbound()/serverbound() on the same registration. \
                 Pick one style: either a single bidirectional handler, or one or more sided handlers."
                .into());
        }
        if !self.bidirectional && !self.sided {
            return Err("No handler was attached before register() was called. Add at least one of clientbound(...), \
                 serverbound(...), or bidirectional(...) so messages have somewhere to go."
                .into());
        }
        if let Some(tag) = &definition.tag {
            if tag.trim().is_empty() {
                return Err("Pipeline tags cannot be blank. Provide a non-empty identifier so other handlers can \
                     target it with before(...) / after(...)."
                    .into());
            }
            if tag.contains([':', '#']) {
                return Err(format!(
                    "Pipeline tag '{tag}' cannot contain ':' or '#'. Tags are namespaced with your extension id \
                     automatically, and '#' is reserved for generated names."
                ));
            }
        }
        if definition.format.is_some() && matches!(definition.channel.kind(), ChannelKind::Packet { .. }) {
            return Err(format!(
                "Channel '{}' reads its packets itself. Use define_packet(...) for it.",
                definition.channel.identifier()
            ));
        }
        Ok(())
    }
}

fn erase<M: 'static>(handler: impl Fn(&mut M) -> HandlerResult + Send + Sync + 'static) -> ErasedHandler {
    Arc::new(move |message| match message.downcast_mut() {
        Some(message) => handler(message),
        None => Err("the message is of another type".into()),
    })
}
