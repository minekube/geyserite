//! Network layer - handles Bedrock client connections and Java server connections
//!
//! Ported from: org/geysermc/geyser/network/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/network
//!
//! This module contains:
//! - `api`: lets extensions handle and send plugin messages and packets
//! - `server`: RunningServer - accepts Bedrock connections over NetherNet, and RakNet if configured
//! - `raknet_server`: the RakNet listener as configured
//! - `nethernet_server`: the NetherNet listener as configured, with built-in signaling
//! - `external_signaling`: registers this server with the external signaling service, if configured
//! - `game_outcome_reporter`: tells that service whether its players got into the game
//! - `nethernet_connection_stats`: how one player's NetherNet connection is doing
//! - `secret_value`: secrets in the config, given as such or as a file
//! - `bedrock_ping_handler`: what a client sees of this server before it joins
//! - `connection_requests`: asks extensions whether a client may connect
//! - `trusted_proxies`: the proxies that may say where a client comes from
//! - `upstream`: UpstreamSession - wrapper around Bedrock client connections
//! - `downstream`: DownstreamSession - wrapper around Java server connections
//! - `receive_buffers`: how much the kernel keeps of what was sent to us, with little memory
//! - `protocol`: Protocol version handling and constants
//! - `login_packet_handler`: how a Bedrock client agrees on a compression and logs in
//! - `login_identity`: checks who a player is that logs in
//! - `handler`: PacketHandler - routes the packets of a client that logged in to their translators
//! - `resource_packs`: how a client gets the resource packs of the server
//! - `codec_processor`: which packets a Bedrock client may send
//! - `java_handler`: JavaPacketHandler - handles packets from Java server (GAME state)
//! - `java_config_handler`: JavaConfigHandler - handles Configuration state packets from Java server
//! - `java_login_handler`: JavaLoginHandler - handles Login state packets from Java server
//! - `unhandled_packets`: what the log says about packets that nobody handles or that fail
//! - `connection_handler`: creates the sessions of new connections and reads their packets
//! - `outbox`: what waits to be sent to a Bedrock client

pub mod api;
mod bedrock_ping_handler;
mod codec_processor;
mod connection_handler;
mod connection_requests;
pub mod downstream;
mod external_signaling;
mod game_outcome_reporter;
pub mod handler;
pub mod health;
pub mod java_config_handler;
pub mod java_handler;
#[cfg(test)]
mod java_handler_tests;
#[cfg(all(test, unix))]
mod robustness_tests;
pub mod java_login_handler;
pub(crate) mod java_packet;
mod join_address;
mod login_identity;
mod login_packet_handler;
#[cfg(test)]
mod memory_tests;
pub mod nethernet_connection_stats;
#[cfg(test)]
mod nesting_tests;
mod nethernet_server;
mod on_its_way;
pub(crate) mod outbox;
pub(crate) mod place;
pub mod protocol;
mod raknet_server;
mod receive_buffers;
mod resource_packs;
mod secret_value;
mod server;
mod trusted_proxies;
pub mod unhandled_packets;
pub mod upstream;

pub use join_address::JoinAddress;

pub use downstream::DownstreamSession;
pub use handler::{PacketHandler, PacketResult, packet_ids};
pub use java_config_handler::JavaConfigHandler;
pub use java_handler::JavaPacketHandler;
pub use java_login_handler::JavaLoginHandler;
pub use protocol::{
    all_supported_versions, get_protocol, is_supported, version_string,
    BedrockProtocol, DEFAULT_BEDROCK_PROTOCOL, DEFAULT_BEDROCK_VERSION,
    MIN_BEDROCK_PROTOCOL, SUPPORTED_PROTOCOLS,
};
pub(crate) use server::RunningServer;
pub use nethernet_server::NetherNetInfo;
pub use external_signaling::{ExternalSignaling, Published};
pub(crate) use bedrock_ping_handler::on_query as server_status;
pub use upstream::UpstreamSession;
