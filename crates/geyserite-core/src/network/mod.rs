//! Network layer - handles Bedrock client connections and Java server connections
//!
//! Ported from: org/geysermc/geyser/network/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/network
//!
//! This module contains:
//! - `server`: RunningServer - accepts Bedrock connections over NetherNet, and RakNet if configured
//! - `nethernet_server`: the NetherNet listener as configured, with built-in signaling
//! - `bedrock_ping_handler`: what a client sees of this server before it joins
//! - `upstream`: UpstreamSession - wrapper around Bedrock client connections
//! - `downstream`: DownstreamSession - wrapper around Java server connections
//! - `protocol`: Protocol version handling and constants
//! - `handler`: PacketHandler - handles login flow and packet routing (Bedrock)
//! - `java_handler`: JavaPacketHandler - handles packets from Java server (GAME state)
//! - `java_config_handler`: JavaConfigHandler - handles Configuration state packets from Java server
//! - `java_login_handler`: JavaLoginHandler - handles Login state packets from Java server
//! - `connection_handler`: creates the sessions of new connections and reads their packets
//! - `bedrock_listener`: BedrockListener - listener configuration trait

pub mod bedrock_listener;
mod bedrock_ping_handler;
mod connection_handler;
pub mod downstream;
pub mod handler;
pub mod java_config_handler;
pub mod java_handler;
pub mod java_login_handler;
mod nethernet_server;
pub mod netty;
pub mod protocol;
pub mod remote_server;
mod server;
pub mod upstream;

pub use bedrock_listener::{BedrockListener, SimpleBedrockListener};
pub use remote_server::{AuthType, DefaultRemoteServer, RemoteServer};
pub use downstream::DownstreamSession;
pub use handler::{PacketHandler, PacketResult, LoginState, packet_ids};
pub use java_config_handler::JavaConfigHandler;
pub use java_handler::JavaPacketHandler;
pub use java_login_handler::JavaLoginHandler;
pub use protocol::{
    all_supported_versions, get_protocol, is_supported, version_string,
    BedrockProtocol, DEFAULT_BEDROCK_PROTOCOL, DEFAULT_BEDROCK_VERSION,
    MIN_BEDROCK_PROTOCOL, SUPPORTED_PROTOCOLS,
};
pub(crate) use server::RunningServer;
pub use server::NetherNetInfo;
pub(crate) use bedrock_ping_handler::on_query as server_status;
pub use upstream::UpstreamSession;
