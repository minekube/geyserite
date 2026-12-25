//! Connection request event
//!
//! Ported from: org/geysermc/geyser/api/event/connection/ConnectionRequestEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/connection/ConnectionRequestEvent.java

use std::net::SocketAddr;

use crate::Event;

/// Called whenever a client attempts to connect to the server, before the connection is accepted
///
/// This event is fired during the initial connection phase and can be cancelled to reject
/// the connection.
pub struct ConnectionRequestEvent {
    /// The IP address of the client attempting to connect
    ip: SocketAddr,

    /// The IP address of the proxy handling the connection (if any)
    proxy_ip: Option<SocketAddr>,

    /// Whether this event is cancelled (connection will be rejected if true)
    cancelled: bool,
}

impl ConnectionRequestEvent {
    /// Creates a new connection request event
    ///
    /// # Arguments
    /// * `ip` - The IP address of the client attempting to connect
    /// * `proxy_ip` - The IP address of the proxy handling the connection (if any)
    pub fn new(ip: SocketAddr, proxy_ip: Option<SocketAddr>) -> Self {
        Self {
            ip,
            proxy_ip,
            cancelled: false,
        }
    }

    /// Gets the IP address of the client attempting to connect
    ///
    /// # Returns
    /// The IP address of the client
    pub fn inet_socket_address(&self) -> SocketAddr {
        self.ip
    }

    /// Gets the IP address of the proxy handling the connection
    ///
    /// Returns `None` if there is no proxy.
    ///
    /// # Returns
    /// The IP address of the proxy, or `None` if no proxy
    pub fn proxy_ip(&self) -> Option<SocketAddr> {
        self.proxy_ip
    }

    /// Gets the cancel status of this event
    ///
    /// If this event is cancelled, the connection will be rejected.
    ///
    /// # Returns
    /// `true` if the event is cancelled
    pub fn is_cancelled(&self) -> bool {
        self.cancelled
    }

    /// Sets the cancel status of this event
    ///
    /// If this event is canceled, the connection will be rejected.
    ///
    /// # Arguments
    /// * `cancelled` - The cancel status to set
    pub fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }

    /// Convenience method to cancel the connection request
    pub fn cancel(&mut self) {
        self.cancelled = true;
    }
}

impl Event for ConnectionRequestEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr};

    #[test]
    fn test_connection_request_creation() {
        let ip = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 19132);
        let event = ConnectionRequestEvent::new(ip, None);

        assert_eq!(event.inet_socket_address(), ip);
        assert!(event.proxy_ip().is_none());
        assert!(!event.is_cancelled());
    }

    #[test]
    fn test_with_proxy() {
        let ip = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 100)), 19132);
        let proxy = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)), 8080);
        let event = ConnectionRequestEvent::new(ip, Some(proxy));

        assert_eq!(event.inet_socket_address(), ip);
        assert_eq!(event.proxy_ip(), Some(proxy));
    }

    #[test]
    fn test_cancellation() {
        let ip = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 19132);
        let mut event = ConnectionRequestEvent::new(ip, None);

        assert!(!event.is_cancelled());

        event.set_cancelled(true);
        assert!(event.is_cancelled());

        event.set_cancelled(false);
        assert!(!event.is_cancelled());

        event.cancel();
        assert!(event.is_cancelled());
    }
}
