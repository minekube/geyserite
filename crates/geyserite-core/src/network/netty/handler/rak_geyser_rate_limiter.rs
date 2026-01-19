//! Rate limiter for RakNet connections
//!
//! Ported from: org/geysermc/geyser/network/netty/handler/RakGeyserRateLimiter.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/netty/handler/RakGeyserRateLimiter.java

use crate::GeyserImpl;
use std::net::IpAddr;

/// Geyser's custom RakNet rate limiter
///
/// Multiplies the max packet count by the address multiplier from SessionManager.
pub struct RakGeyserRateLimiter {
    // Note: We don't store SessionManager; we access it via GeyserImpl when needed
}

impl RakGeyserRateLimiter {
    /// Handler name for the Netty pipeline
    pub const NAME: &'static str = "rak-geyser-rate-limiter";

    /// Creates a new rate limiter.
    ///
    /// # Arguments
    /// * `_channel` - The RakNet server channel (unused in Rust implementation as
    ///   rak-rs handles rate limiting configuration differently)
    pub fn new(_channel: &RakServerChannel) -> Self {
        Self {}
    }

    /// Gets the maximum packet count for an address
    ///
    /// Multiplies the base count by the address multiplier.
    ///
    /// # Arguments
    /// * `address` - The IP address
    ///
    /// # Returns
    /// The maximum packet count
    pub fn get_address_max_packet_count(&self, address: IpAddr) -> usize {
        let base_count = self.get_base_max_packet_count();
        let multiplier = GeyserImpl::instance()
            .session_manager()
            .get_address_multiplier(&address);
        base_count * multiplier
    }

    /// Gets the base maximum packet count (from parent implementation)
    fn get_base_max_packet_count(&self) -> usize {
        // Default from RakServerRateLimiter
        100
    }
}

/// Network-raknet RakServerChannel equivalent.
///
/// In network-raknet (Java), this represents the server-side RakNet channel.
/// In rak-rs, the `Listener` type serves this purpose. Kept for API compatibility.
pub struct RakServerChannel;
