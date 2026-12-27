//! Lets extensions handle and send plugin messages and packets
//!
//! An extension listens to `SessionDefineNetworkChannelsEvent` and registers its handlers there.
//! The channels for packets are made here, because the API crate knows no packets. To send something
//! later, `SessionConnection::new` gives the connection of a session, which has a `network()`.
//!
//! - `geyser_network`: who gets a message, one per session
//! - `pipeline`: the order of the handlers of a channel
//! - `packet_access`: reads and writes packets for typed channels
//! - `session_network`: where the packets of a session pass the handlers, and how extensions send

mod geyser_network;
mod packet_access;
mod pipeline;
mod session_network;
#[cfg(test)]
mod tests;

pub use geyser_network::GeyserNetwork;
pub use packet_access::{any_bedrock_channel, any_java_channel, bedrock_channel, java_channel};
#[cfg(test)]
pub(crate) use session_network::define_event;
pub(crate) use session_network::{define_network_channels, log_failure};
