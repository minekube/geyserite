//! Proxy server handler for HAProxy protocol
//!
//! Ported from: org/geysermc/geyser/network/netty/proxy/ProxyServerHandler.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/netty/proxy/ProxyServerHandler.java
//!
//! Handles incoming proxy protocol messages to determine client's real IP address

use std::net::SocketAddr;

/// Handler for HAProxy PROXY protocol
pub struct ProxyServerHandler {
    proxy_address: Option<SocketAddr>,
}

impl ProxyServerHandler {
    pub fn new() -> Self {
        Self {
            proxy_address: None,
        }
    }

    /// Processes a proxy protocol message to extract the real client address
    pub fn channel_read(&mut self, _msg: &[u8]) {
        // TODO: Parse HAProxy PROXY protocol header
        // - Extract source IP and port
        // - Store in proxy_address
        // - Forward to next handler
    }

    pub fn get_proxy_address(&self) -> Option<SocketAddr> {
        self.proxy_address
    }
}

impl Default for ProxyServerHandler {
    fn default() -> Self {
        Self::new()
    }
}
