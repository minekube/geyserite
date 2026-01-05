//! Network types and configuration
//!
//! Ported from: org/geysermc/geyser/api/network/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/network

use std::net::SocketAddr;
use serde::{Deserialize, Serialize};

/// Authentication type for connecting to Java servers
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AuthType {
    /// Online mode - requires Microsoft authentication
    #[default]
    Online,
    /// Offline mode - no authentication required
    Offline,
    /// Floodgate - authentication via Floodgate plugin
    Floodgate,
}

/// Configuration for the Bedrock listener
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BedrockListener {
    /// Address to bind to
    pub address: SocketAddr,
    /// MOTD to display
    pub motd1: String,
    pub motd2: String,
    /// Server name shown in server list
    pub server_name: String,
    /// Enable proxy protocol (HAProxy)
    pub enable_proxy_protocol: bool,
}

impl Default for BedrockListener {
    fn default() -> Self {
        Self {
            address: "0.0.0.0:19132".parse().unwrap(),
            motd1: "Geyserite".to_string(),
            motd2: "".to_string(),
            server_name: "Geyserite".to_string(),
            enable_proxy_protocol: false,
        }
    }
}

/// Configuration for the remote Java server
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteServer {
    /// Address of the Java server
    pub address: String,
    /// Port of the Java server
    pub port: u16,
    /// Authentication type
    pub auth_type: AuthType,
}

impl Default for RemoteServer {
    fn default() -> Self {
        Self {
            address: "127.0.0.1".to_string(),
            port: 25565,
            auth_type: AuthType::Online,
        }
    }
}
