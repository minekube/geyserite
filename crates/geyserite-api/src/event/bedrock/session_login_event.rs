//! Event called when a session has logged in and is about to connect to a remote Java server
//!
//! Ported from: org/geysermc/geyser/api/event/bedrock/SessionLoginEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/bedrock/SessionLoginEvent.java

use crate::connection::GeyserConnection;
use crate::network::RemoteServer;
use crate::Event;
use std::collections::HashMap;

/// Called when a session has logged in, and is about to connect to a remote Java server.
/// This event is cancellable, and can be used to prevent the player from connecting to the remote server.
///
/// Ported from: org/geysermc/geyser/api/event/bedrock/SessionLoginEvent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/bedrock/SessionLoginEvent.java
pub struct SessionLoginEvent {
    connection: Box<dyn GeyserConnection>,
    remote_server: RemoteServer,
    cancelled: bool,
    disconnect_reason: Option<String>,
    cookies: HashMap<String, Vec<u8>>,
    transferring: bool,
}

impl SessionLoginEvent {
    /// Create a new session login event
    ///
    /// # Parameters
    /// - `connection`: The connection logging in
    /// - `remote_server`: The remote server to connect to
    /// - `cookies`: Map of cookies from possible previous session
    pub fn new(
        connection: Box<dyn GeyserConnection>,
        remote_server: RemoteServer,
        cookies: HashMap<String, Vec<u8>>,
    ) -> Self {
        Self {
            connection,
            remote_server,
            cancelled: false,
            disconnect_reason: None,
            cookies,
            transferring: false,
        }
    }

    /// Get the connection
    pub fn connection(&self) -> &dyn GeyserConnection {
        &*self.connection
    }

    /// Returns whether the event is cancelled
    ///
    /// # Returns
    /// The cancel status of the event
    pub fn is_cancelled(&self) -> bool {
        self.cancelled
    }

    /// Cancels the login event, and disconnects the player.
    /// If cancelled, the player disconnects without connecting to the remote server.
    /// This method will use a default disconnect reason. To specify one, use `set_cancelled_with_reason`.
    ///
    /// # Parameters
    /// - `cancelled`: If the login event should be cancelled
    pub fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }

    /// Cancels the login event, and disconnects the player with the specified reason.
    /// If cancelled, the player disconnects without connecting to the remote server.
    ///
    /// # Parameters
    /// - `cancelled`: If the login event should be cancelled
    /// - `disconnect_reason`: The reason for the cancellation
    pub fn set_cancelled_with_reason(&mut self, cancelled: bool, disconnect_reason: String) {
        self.cancelled = cancelled;
        self.disconnect_reason = Some(disconnect_reason);
    }

    /// Returns the reason for the cancellation, or None if there is no reason given
    ///
    /// # Returns
    /// The reason for the cancellation
    pub fn disconnect_reason(&self) -> Option<&str> {
        self.disconnect_reason.as_deref()
    }

    /// Gets the remote server the session will attempt to connect to
    ///
    /// # Returns
    /// The remote server the session will attempt to connect to
    pub fn remote_server(&self) -> &RemoteServer {
        &self.remote_server
    }

    /// Sets the remote server to connect the session to.
    /// This method will only work as expected on standalone platform,
    /// as on other Geyser platforms, the remote server is not determined by Geyser.
    ///
    /// # Parameters
    /// - `remote_server`: The remote server to connect to
    pub fn set_remote_server(&mut self, remote_server: RemoteServer) {
        self.remote_server = remote_server;
    }

    /// Sets a map of cookies from a possible previous session. The Java server can send and request these
    /// to store information on the client across server transfers.
    ///
    /// # Parameters
    /// - `cookies`: The map of cookies to set
    pub fn set_cookies(&mut self, cookies: HashMap<String, Vec<u8>>) {
        self.cookies = cookies;
    }

    /// Gets a map of the sessions cookies, if set
    ///
    /// # Returns
    /// The connection's cookies
    pub fn cookies(&self) -> &HashMap<String, Vec<u8>> {
        &self.cookies
    }

    /// Gets a mutable reference to the cookies map
    pub fn cookies_mut(&mut self) -> &mut HashMap<String, Vec<u8>> {
        &mut self.cookies
    }

    /// Determines the connection intent of the connection. Like in Geyser the Java server isn't told
    /// about it, so this has no effect on how the player joins.
    ///
    /// # Parameters
    /// - `transferring`: Whether this is a transfer
    pub fn set_transferring(&mut self, transferring: bool) {
        self.transferring = transferring;
    }

    /// Gets whether this login attempt to the Java server has the transfer intent
    ///
    /// # Returns
    /// Whether this is a transfer
    pub fn transferring(&self) -> bool {
        self.transferring
    }
}

impl Event for SessionLoginEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
}
