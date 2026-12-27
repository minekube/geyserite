//! Network types and configuration
//!
//! Ported from: org/geysermc/geyser/api/network/AuthType.java
//! Ported from: org/geysermc/geyser/api/network/BedrockListener.java
//! Ported from: org/geysermc/geyser/api/network/RemoteServer.java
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

use serde::{Deserialize, Serialize};
use std::net::{SocketAddr, ToSocketAddrs};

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
    /// An external signaling service, which this server registers with
    Nxs,
    /// Both of them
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
    pub nxs: NxsConfig,
}

impl Default for SignalingConfig {
    fn default() -> Self {
        Self {
            mode: SignalingMode::default(),
            advertise_addresses: Vec::new(),
            stun_discovery: true,
            builtin: BuiltinSignalingConfig::default(),
            nxs: NxsConfig::default(),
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

/// Settings for the external signaling service, which only the modes that name it use.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NxsConfig {
    /// Or `file:/path/to/token`. Empty registers without an account
    pub token: String,
    pub endpoint: String,
}

impl Default for NxsConfig {
    fn default() -> Self {
        Self { token: String::new(), endpoint: "https://agent.warden.cloud".to_string() }
    }
}

/// Configuration for the Bedrock listener
///
/// Ported from: org/geysermc/geyser/configuration/GeyserConfig.java (BedrockConfig)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct BedrockListener {
    /// The address to bind on
    pub address: String,
    /// Built-in signaling uses it over TCP, and over UDP it belongs to RakNet if that is on, else
    /// to NetherNet
    pub port: u16,
    /// The UDP port of NetherNet connections, 0 for `port`
    pub webrtc_port: u16,
    pub transport: Transport,
    pub signaling: SignalingConfig,
}

impl BedrockListener {
    /// Where to listen. A host name is looked up.
    pub fn socket_address(&self) -> std::io::Result<SocketAddr> {
        (self.address.as_str(), self.port)
            .to_socket_addrs()?
            .next()
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "the Bedrock address has no IP address"))
    }
}

impl Default for BedrockListener {
    fn default() -> Self {
        Self {
            address: "0.0.0.0".to_string(),
            port: 19132,
            webrtc_port: 0,
            transport: Transport::default(),
            signaling: SignalingConfig::default(),
        }
    }
}

/// Configuration for the remote Java server
///
/// Ported from: org/geysermc/geyser/configuration/GeyserRemoteConfig.java (RemoteConfig)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct RemoteServer {
    /// Address of the Java server
    pub address: String,
    /// Port of the Java server
    pub port: u16,
    /// Authentication type (online, offline, or floodgate)
    pub auth_type: AuthType,
    /// Whether to forward the hostname that the Bedrock client used to connect to the Java server.
    /// Designed for forced hosts on proxies.
    pub forward_hostname: bool,
    /// Whether to follow the SRV record of the address if there is no host with that name. Only for
    /// servers that an extension chooses, the one in the config is looked up at the start.
    #[serde(skip)]
    pub resolve_srv: bool,
}

impl Default for RemoteServer {
    fn default() -> Self {
        Self {
            address: "127.0.0.1".to_string(),
            port: 25565,
            auth_type: AuthType::Online,
            forward_hostname: false,
            resolve_srv: false,
        }
    }
}
