//! Network types and configuration
//!
//! Ported from: org/geysermc/geyser/api/network/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/network

mod channel;
mod connection;
mod error;
pub mod message;
mod state;

pub use channel::*;
pub use connection::*;
pub use error::*;
pub use state::*;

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

/// How Bedrock players can connect.
///
/// Ported from: org/geysermc/geyser/configuration/GeyserConfig.java (BedrockConfig.Transport)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Transport {
    /// WebRTC data channels, which Bedrock Edition uses since 26.60
    #[default]
    NetherNet,
    /// NetherNet, and RakNet for older clients. Each needs its own UDP port
    Both,
}

impl Transport {
    /// Whether RakNet clients are accepted.
    pub fn raknet(self) -> bool {
        self == Self::Both
    }
}

/// How Bedrock players find this server when using NetherNet.
///
/// Ported from: org/geysermc/geyser/configuration/GeyserConfig.java (SignalingConfig.Mode)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SignalingMode {
    /// This server answers players itself, on the Bedrock port over TCP
    #[default]
    Builtin,
    /// An external signaling service. Not supported yet
    Nxs,
    /// Both of them. Not supported yet
    Hybrid,
}

/// Signaling is how Bedrock players find this server to set up a NetherNet connection to it.
///
/// Ported from: org/geysermc/geyser/configuration/GeyserConfig.java (SignalingConfig)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct SignalingConfig {
    pub mode: SignalingMode,
    /// The addresses sent to connecting players for the NetherNet connection, such as
    /// `play.example.com`, `198.51.100.1` or `[2001:db8::1]:19133`. Without a port, the NetherNet
    /// UDP port is used. When empty, this machine's own addresses are sent, plus the address the
    /// player typed in.
    pub advertise_addresses: Vec<String>,
    /// Asks STUN servers for this machine's address when `advertise_addresses` is empty
    pub stun_discovery: bool,
    pub builtin: BuiltinSignalingConfig,
}

impl Default for SignalingConfig {
    fn default() -> Self {
        Self {
            mode: SignalingMode::default(),
            advertise_addresses: Vec::new(),
            stun_discovery: true,
            builtin: BuiltinSignalingConfig::default(),
        }
    }
}

/// Settings for built-in signaling.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BuiltinSignalingConfig {
    pub https: SignalingHttpsConfig,
}

/// Settings for serving built-in signaling over HTTPS, which refuses plain HTTP then.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct SignalingHttpsConfig {
    /// A PEM certificate chain, or a PKCS12 file if `private_key` is empty
    pub certificate: String,
    pub private_key: String,
    /// Of the PKCS12 file or an encrypted private key, or `file:/path/to/password`
    pub password: String,
}

/// Configuration for the Bedrock listener
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BedrockListener {
    /// Address to bind to. Built-in signaling uses its port over TCP, and over UDP it belongs to
    /// RakNet if that is on, else to NetherNet
    pub address: SocketAddr,
    /// The UDP port of NetherNet connections, 0 for the port in `address`
    #[serde(rename = "webrtc-port")]
    pub webrtc_port: u16,
    pub transport: Transport,
    pub signaling: SignalingConfig,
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
            webrtc_port: 0,
            transport: Transport::default(),
            signaling: SignalingConfig::default(),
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
