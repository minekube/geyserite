//! Geyser Bedrock peer with proxied address support
//!
//! Ported from: org/geysermc/geyser/network/GeyserBedrockPeer.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/GeyserBedrockPeer.java

use std::net::SocketAddr;

/// Bedrock peer that supports proxied addresses
pub struct GeyserBedrockPeer {
    proxied_address: Option<SocketAddr>,
    socket_address: SocketAddr,
}

impl GeyserBedrockPeer {
    /// Creates a new Geyser Bedrock peer
    pub fn new(socket_address: SocketAddr) -> Self {
        Self {
            proxied_address: None,
            socket_address,
        }
    }

    /// Gets the real address (proxied if set, otherwise socket address)
    pub fn get_real_address(&self) -> SocketAddr {
        self.proxied_address.unwrap_or(self.socket_address)
    }

    /// Sets the proxied address
    pub fn set_proxied_address(&mut self, proxied_address: SocketAddr) {
        self.proxied_address = Some(proxied_address);
    }

    /// Gets the socket address
    pub fn get_socket_address(&self) -> SocketAddr {
        self.socket_address
    }
}
