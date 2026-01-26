//! Network layer - handles Bedrock client connections and Java server connections
//!
//! Ported from: org/geysermc/geyser/network/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/network
//!
//! This module contains:
//! - `server`: GeyserServer - the Bedrock listener that accepts connections
//! - `upstream`: UpstreamSession - wrapper around Bedrock client connections
//! - `downstream`: DownstreamSession - wrapper around Java server connections
//! - `protocol`: Protocol version handling and constants
//! - `handler`: PacketHandler - handles login flow and packet routing (Bedrock)
//! - `java_handler`: JavaPacketHandler - handles packets from Java server (GAME state)
//! - `java_config_handler`: JavaConfigHandler - handles Configuration state packets from Java server
//! - `java_login_handler`: JavaLoginHandler - handles Login state packets from Java server
//! - `connection_handler`: ConnectionHandler - spawns session tasks for new connections
//! - `bedrock_listener`: BedrockListener - listener configuration trait

pub mod bedrock_listener;
pub mod connection_handler;
pub mod downstream;
pub mod handler;
pub mod java_config_handler;
pub mod java_handler;
pub mod java_login_handler;
pub mod netty;
pub mod protocol;
pub mod remote_server;
pub mod server;
pub mod upstream;

pub use bedrock_listener::{BedrockListener, SimpleBedrockListener};
pub use remote_server::{AuthType, DefaultRemoteServer, RemoteServer};
pub use connection_handler::ConnectionHandler;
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
pub use server::GeyserServer;
pub use upstream::UpstreamSession;
