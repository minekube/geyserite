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
//!
//! ## Example
//!
//! ```ignore
//! use bedrock_protocol_rs::network::{Listener, Connection};
//!
//! // Create and start a server
//! let mut listener = Listener::bind("0.0.0.0:19132").await?;
//! listener.start().await?;
//!
//! // Accept connections
//! while let Ok(conn) = listener.accept().await {
//!     tokio::spawn(async move {
//!         handle_connection(conn).await;
//!     });
//! }
//! ```

mod connection;
mod listener;
mod error;
mod packet_codec;
mod encryption;
pub mod nethernet;

pub use connection::Connection;
pub use listener::Listener;
pub use error::ConnectionError;
pub use packet_codec::{PacketCodec, CompressionAlgorithm};

// Re-export rak-rs types that users may need
pub use rak_rs::mcpe::motd::{Gamemode, Motd};
