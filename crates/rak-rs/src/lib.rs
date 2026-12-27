//! RakNet for Bedrock, as CloudburstMC/Network's `transport-raknet` implements it.
//!
//! - [`Listener`] binds a UDP socket, answers pings and hands out a [`Connection`] per client
//! - [`Client`] opens a [`Connection`] to a server
//! - [`Session`] is the protocol itself, without sockets or tasks
//! - [`proxy_protocol`] reads the PROXY protocol headers of a proxy in front of the server

mod bit_queue;
pub mod client;
mod connection;
mod datagram;
pub mod protocol;
pub mod proxy_protocol;
mod server;
mod session;
mod sliding_window;
mod split_packet;
mod statistics;
mod ticks;
mod unfinished;

pub use client::Client;
pub use connection::{Connection, DisconnectReason, SendError};
pub use protocol::Reliability;
pub use server::cookie::{CookieMode, Cookies};
pub use server::{Listener, ListenerConfig, ServerHandler, Throttle, Throttled};
pub use session::{Priority, Session};
pub use statistics::Statistics;
pub use unfinished::{limit_unfinished_bytes, unfinished_bytes, Share as UnfinishedShare};
