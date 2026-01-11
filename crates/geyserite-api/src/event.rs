//! Event system traits
//!
//! Ported from:
//! - org/geysermc/geyser/api/event/EventBus.java
//! - org/geysermc/geyser/api/event/EventRegistrar.java
//! - org/geysermc/geyser/api/event/EventSubscriber.java
//! - org/geysermc/geyser/api/event/connection/ConnectionEvent.java
//! - org/geysermc/geyser/api/event/bedrock/SessionInitializeEvent.java
//! - org/geysermc/geyser/api/event/bedrock/SessionJoinEvent.java
//! - org/geysermc/geyser/api/event/lifecycle/GeyserDefineCustomSkullsEvent.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/event

use std::any::Any;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};

/// Marker trait for all events in Geyserite
pub trait Event: Any + Send + Sync + 'static {}

/// Trait for events that can be cancelled
pub trait Cancellable: Event {
    /// Check if this event is cancelled
    fn is_cancelled(&self) -> bool;

    /// Set the cancelled state
    fn set_cancelled(&self, cancelled: bool);
}

/// Event registrar for subscribing to events
///
/// Represents an owner for an event that allows it to be registered through an EventBus.
///
/// Ported from: org/geysermc/geyser/api/event/EventRegistrar.java
pub trait EventRegistrar: Send + Sync {
    /// Subscribe to events of type E
    fn subscribe<E: Event, F>(&self, handler: F)
    where
        F: Fn(&E) + Send + Sync + 'static;
}

/// Event bus for firing and subscribing to events
///
/// Represents a bus capable of subscribing or "listening" to events and firing them.
///
/// Ported from: org/geysermc/geyser/api/event/EventBus.java
pub trait EventBus: EventRegistrar {
    /// Fire an event to all subscribers
    fn fire<E: Event>(&self, event: &E);
}

/// Represents a subscribed listener to an Event
///
/// Wraps around the event and is capable of unsubscribing from the event
/// or giving information about it.
///
/// Ported from: org/geysermc/geyser/api/event/EventSubscriber.java
pub trait EventSubscriber<R: EventRegistrar, E: Event>: Send + Sync {
    /// Get the registrar that owns this subscriber
    fn owner(&self) -> &R;
    
    /// Unsubscribe this listener from the event bus
    fn unsubscribe(&self);
    
    /// Check if this subscriber is still active
    fn is_active(&self) -> bool;
}

// Lifecycle events
/// Fired before Geyser initializes
pub struct GeyserPreInitializeEvent;
impl Event for GeyserPreInitializeEvent {}

/// Fired after Geyser initializes
pub struct GeyserPostInitializeEvent;
impl Event for GeyserPostInitializeEvent {}

/// Fired when Geyser shuts down
pub struct GeyserShutdownEvent;
impl Event for GeyserShutdownEvent {}

// Connection events

/// Fired when a client attempts to connect to the server, before the connection is accepted.
///
/// If this event is cancelled, the connection will be rejected.
/// Ported from: org/geysermc/geyser/api/event/connection/ConnectionRequestEvent.java
pub struct ConnectionRequestEvent {
    /// The IP address of the client attempting to connect
    pub address: SocketAddr,
    /// The IP address of the proxy handling the connection (if any)
    pub proxy_address: Option<SocketAddr>,
    /// Whether this event has been cancelled
    cancelled: AtomicBool,
}

impl ConnectionRequestEvent {
    /// Create a new connection request event
    pub fn new(address: SocketAddr, proxy_address: Option<SocketAddr>) -> Self {
        Self {
            address,
            proxy_address,
            cancelled: AtomicBool::new(false),
        }
    }
}

impl Event for ConnectionRequestEvent {}

impl Cancellable for ConnectionRequestEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }

    fn set_cancelled(&self, cancelled: bool) {
        self.cancelled.store(cancelled, Ordering::Release);
    }
}

// Session events

/// Fired when a Geyser session disconnects.
///
/// Extensions can modify the disconnect reason that is shown to the player.
///
/// Ported from: org/geysermc/geyser/api/event/bedrock/SessionDisconnectEvent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/bedrock/SessionDisconnectEvent.java
pub struct SessionDisconnectEvent {
    /// The UUID of the session that disconnected (if known)
    pub session_uuid: Option<uuid::Uuid>,
    /// The xuid of the disconnecting player (if known)
    pub xuid: Option<String>,
    /// The disconnect reason message
    pub disconnect_reason: parking_lot::RwLock<String>,
}

impl SessionDisconnectEvent {
    /// Create a new session disconnect event
    pub fn new(session_uuid: Option<uuid::Uuid>, xuid: Option<String>, reason: impl Into<String>) -> Self {
        Self {
            session_uuid,
            xuid,
            disconnect_reason: parking_lot::RwLock::new(reason.into()),
        }
    }

    /// Get the disconnect reason
    pub fn disconnect_reason(&self) -> String {
        self.disconnect_reason.read().clone()
    }

    /// Set the disconnect reason (for extensions to modify the message shown to the player)
    pub fn set_disconnect_reason(&self, reason: impl Into<String>) {
        *self.disconnect_reason.write() = reason.into();
    }
}

impl Event for SessionDisconnectEvent {}

// Java server events

/// Fired when the Java server sends a transfer request to a different Java server.
///
/// Extensions can listen to this event and set a target server ip/port for Bedrock players
/// to be transferred to. If bedrockHost and bedrockPort are not set, the player will be
/// disconnected.
///
/// Ported from: org/geysermc/geyser/api/event/java/ServerTransferEvent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/java/ServerTransferEvent.java
pub struct ServerTransferEvent {
    /// The UUID of the session being transferred
    pub session_uuid: Option<uuid::Uuid>,
    /// The host that the Java server requests a transfer to
    pub host: String,
    /// The port that the Java server requests a transfer to
    pub port: i32,
    /// The host that the Bedrock player should try and connect to
    bedrock_host: parking_lot::RwLock<Option<String>>,
    /// The port that the Bedrock player should try and connect to
    bedrock_port: parking_lot::RwLock<i32>,
}

impl ServerTransferEvent {
    /// Create a new server transfer event
    pub fn new(session_uuid: Option<uuid::Uuid>, host: impl Into<String>, port: i32) -> Self {
        Self {
            session_uuid,
            host: host.into(),
            port,
            bedrock_host: parking_lot::RwLock::new(None),
            bedrock_port: parking_lot::RwLock::new(-1),
        }
    }

    /// Get the host that the Bedrock player should try and connect to.
    /// Returns None if not set, in which case the player will be disconnected.
    pub fn bedrock_host(&self) -> Option<String> {
        self.bedrock_host.read().clone()
    }

    /// Set the host for the Bedrock player to be transferred to
    pub fn set_bedrock_host(&self, host: impl Into<String>) {
        let host = host.into();
        if !host.is_empty() {
            *self.bedrock_host.write() = Some(host);
        }
    }

    /// Get the port that the Bedrock player should try and connect to.
    /// Returns -1 if not set.
    pub fn bedrock_port(&self) -> i32 {
        *self.bedrock_port.read()
    }

    /// Set the port for the Bedrock player to be transferred to
    pub fn set_bedrock_port(&self, port: i32) {
        if port >= 0 && port <= 65535 {
            *self.bedrock_port.write() = port;
        }
    }
}

impl Event for ServerTransferEvent {}

// Connection base event
/// An event that contains a GeyserConnection
///
/// Ported from: org/geysermc/geyser/api/event/connection/ConnectionEvent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/connection/ConnectionEvent.java
pub struct ConnectionEvent {
    /// The connection associated with this event
    connection: Box<dyn crate::connection::GeyserConnection>,
}

impl ConnectionEvent {
    /// Create a new connection event
    pub fn new(connection: Box<dyn crate::connection::GeyserConnection>) -> Self {
        Self { connection }
    }

    /// Gets the GeyserConnection
    pub fn connection(&self) -> &dyn crate::connection::GeyserConnection {
        &*self.connection
    }
}

impl Event for ConnectionEvent {}

/// Called when Geyser initialises a session for a new bedrock client
///
/// Ported from: org/geysermc/geyser/api/event/bedrock/SessionInitializeEvent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/bedrock/SessionInitializeEvent.java
pub struct SessionInitializeEvent {
    /// The connection being initialized
    connection: Box<dyn crate::connection::GeyserConnection>,
}

impl SessionInitializeEvent {
    /// Create a new session initialize event
    pub fn new(connection: Box<dyn crate::connection::GeyserConnection>) -> Self {
        Self { connection }
    }

    /// Gets the GeyserConnection
    pub fn connection(&self) -> &dyn crate::connection::GeyserConnection {
        &*self.connection
    }
}

impl Event for SessionInitializeEvent {}

/// Called when Geyser session connected to a Java remote server and is in a play-ready state
///
/// Ported from: org/geysermc/geyser/api/event/bedrock/SessionJoinEvent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/bedrock/SessionJoinEvent.java
pub struct SessionJoinEvent {
    /// The connection that has joined
    connection: Box<dyn crate::connection::GeyserConnection>,
}

impl SessionJoinEvent {
    /// Create a new session join event
    pub fn new(connection: Box<dyn crate::connection::GeyserConnection>) -> Self {
        Self { connection }
    }

    /// Gets the GeyserConnection
    pub fn connection(&self) -> &dyn crate::connection::GeyserConnection {
        &*self.connection
    }
}

impl Event for SessionJoinEvent {}

/// The type of texture provided for custom skulls
///
/// Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserDefineCustomSkullsEvent.SkullTextureType
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SkullTextureType {
    /// Username
    Username,
    /// UUID
    Uuid,
    /// Base64 encoded profile
    Profile,
    /// Skin hash
    SkinHash,
}

/// Called on Geyser's startup when looking for custom skulls
///
/// Custom skulls must be registered through this event.
/// This event will not be called if the "add-non-bedrock-items" setting is disabled in the Geyser config.
///
/// Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserDefineCustomSkullsEvent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserDefineCustomSkullsEvent.java
pub trait GeyserDefineCustomSkullsEvent: Event {
    /// Registers the given username, UUID, base64 encoded profile, or skin hash as a custom skull block
    ///
    /// # Arguments
    /// * `texture` - The username, UUID, base64 encoded profile, or skin hash
    /// * `texture_type` - The type of texture provided
    fn register(&mut self, texture: &str, texture_type: SkullTextureType);
}
