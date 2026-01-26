//! Network types and configuration
//!
//! Ported from: org/geysermc/geyser/api/network/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/network

use std::net::SocketAddr;
use serde::{Deserialize, Serialize};

/// Authentication type for connecting to Java servers
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AuthType {
    /// Online mode - requires Microsoft authentication
    #[default]
    Online,
    /// Offline mode - no authentication required
    Offline,
    /// Floodgate - authentication via Floodgate plugin
    Floodgate,
}

impl AuthType {
    /// Check if this auth type requires Xbox Live authentication
    pub fn requires_xbox_auth(&self) -> bool {
        matches!(self, AuthType::Online)
    }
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
    #[serde(default)]
    pub enable_proxy_protocol: bool,
    /// Whitelisted IPs for proxy protocol (CIDR notation supported)
    ///
    /// When enable_proxy_protocol is true and this list is non-empty,
    /// only connections from these IPs/subnets will be accepted.
    /// Example: ["127.0.0.1", "10.0.0.0/8", "192.168.1.0/24"]
    #[serde(default)]
    pub proxy_protocol_whitelist: Vec<String>,
}

impl Default for BedrockListener {
    fn default() -> Self {
        Self {
            address: "0.0.0.0:19132".parse().unwrap(),
            motd1: "Geyserite".to_string(),
            motd2: "".to_string(),
            server_name: "Geyserite".to_string(),
            enable_proxy_protocol: false,
            proxy_protocol_whitelist: Vec::new(),
        }
    }
}

/// Configuration for the remote Java server
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RemoteServer {
    /// Address of the Java server
    pub address: String,
    /// Port of the Java server
    pub port: u16,
    /// Authentication type (online, offline, or floodgate)
    #[serde(rename = "auth-type")]
    pub auth_type: AuthType,
    /// Whether to forward the hostname that the Bedrock client used to connect to the Java server.
    /// Designed for forced hosts on proxies.
    #[serde(default, rename = "forward-hostname")]
    pub forward_hostname: bool,
}

impl Default for RemoteServer {
    fn default() -> Self {
        Self {
            address: "127.0.0.1".to_string(),
            port: 25565,
            auth_type: AuthType::Online,
            forward_hostname: false,
        }
    }
}
