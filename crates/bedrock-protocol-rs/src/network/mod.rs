//! Networking layer for Bedrock protocol
//!
//! This module provides RakNet and NetherNet networking for Bedrock Edition,
//! behind one `Connection` with our packet serialization system.
//!
//! ## Architecture
//!
//! - `Listener` - Server listener that accepts incoming RakNet connections
//! - `nethernet` - The same for NetherNet (WebRTC), and its HTTP signaling
//! - `Connection` - Individual client connection with packet send/recv
//! - `ConnectionError` - Network error types

mod connection;
mod listener;
mod error;
mod ip_range_set;
mod packet_codec;
mod shared_blocks;
mod deflate;
mod inflate;
mod encryption;
mod traffic;
#[cfg(any(test, feature = "test-utils"))]
pub mod testing;
pub mod external_signaling;
pub mod nethernet;

pub use connection::Connection;
pub use ip_range_set::IpRangeSet;
pub use listener::{Listener, RakNetConfig};
pub use error::ConnectionError;
pub use packet_codec::{size_in_batch, CompressionAlgorithm, PacketCodec};
pub use rak_rs::{
    limit_unfinished_bytes, unfinished_bytes, CookieMode, DisconnectReason, ListenerConfig, Statistics as RakNetStats,
    Throttle,
};
pub use shared_blocks::{forget_old as forget_old_blocks, set_room_for_crowds};
pub use traffic::{Flow, Moved, Traffic};
