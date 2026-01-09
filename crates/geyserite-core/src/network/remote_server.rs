//! Remote Java server configuration
//!
//! Ported from: org/geysermc/geyser/api/network/RemoteServer.java
//!              org/geysermc/geyser/api/network/AuthType.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/network

/// Authentication type for Java server connection
///
/// Ported from: org/geysermc/geyser/api/network/AuthType.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/network/AuthType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AuthType {
    /// Offline mode (no authentication)
    Offline,
    /// Online mode (Microsoft/Mojang authentication)
    #[default]
    Online,
    /// Floodgate authentication (Bedrock account linking)
    Floodgate,
}

impl AuthType {
    /// Get AuthType from string name (case-insensitive)
    pub fn from_name(name: &str) -> Self {
        match name.to_uppercase().as_str() {
            "OFFLINE" => AuthType::Offline,
            "ONLINE" => AuthType::Online,
            "FLOODGATE" => AuthType::Floodgate,
            _ => AuthType::Online, // Default to Online on unknown
        }
    }

    /// Get the name of this auth type
    pub fn name(&self) -> &'static str {
        match self {
            AuthType::Offline => "OFFLINE",
            AuthType::Online => "ONLINE",
            AuthType::Floodgate => "FLOODGATE",
        }
    }
}

/// Remote Java server trait
///
/// Represents the Java server that Geyser is connecting to.
///
/// Ported from: org/geysermc/geyser/api/network/RemoteServer.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/network/RemoteServer.java
pub trait RemoteServer: Send + Sync {
    /// Get the IP address of the remote server
    fn address(&self) -> &str;

    /// Get the port of the remote server
    fn port(&self) -> u16;

    /// Get the protocol version of the remote server
    fn protocol_version(&self) -> i32;

    /// Get the Minecraft version of the remote server
    fn minecraft_version(&self) -> &str;

    /// Get the authentication type required by the remote server
    fn auth_type(&self) -> AuthType;

    /// Whether to attempt to resolve the SRV record for this server
    fn resolve_srv(&self) -> bool;
}

/// Default remote server implementation
#[derive(Debug, Clone)]
pub struct DefaultRemoteServer {
    /// Server address
    pub address: String,
    /// Server port
    pub port: u16,
    /// Protocol version
    pub protocol_version: i32,
    /// Minecraft version string
    pub minecraft_version: String,
    /// Authentication type
    pub auth_type: AuthType,
    /// Whether to resolve SRV records
    pub resolve_srv: bool,
}

impl DefaultRemoteServer {
    /// Create a new default remote server
    pub fn new(address: impl Into<String>, port: u16) -> Self {
        Self {
            address: address.into(),
            port,
            protocol_version: 0,
            minecraft_version: String::new(),
            auth_type: AuthType::Online,
            resolve_srv: false,
        }
    }

    /// Set the protocol version
    pub fn with_protocol_version(mut self, version: i32) -> Self {
        self.protocol_version = version;
        self
    }

    /// Set the Minecraft version
    pub fn with_minecraft_version(mut self, version: impl Into<String>) -> Self {
        self.minecraft_version = version.into();
        self
    }

    /// Set the auth type
    pub fn with_auth_type(mut self, auth_type: AuthType) -> Self {
        self.auth_type = auth_type;
        self
    }

    /// Set whether to resolve SRV
    pub fn with_resolve_srv(mut self, resolve: bool) -> Self {
        self.resolve_srv = resolve;
        self
    }
}

impl Default for DefaultRemoteServer {
    fn default() -> Self {
        Self {
            address: "127.0.0.1".to_string(),
            port: 25565,
            protocol_version: 767, // 1.21 protocol
            minecraft_version: "1.21".to_string(),
            auth_type: AuthType::Online,
            resolve_srv: false,
        }
    }
}

impl RemoteServer for DefaultRemoteServer {
    fn address(&self) -> &str {
        &self.address
    }

    fn port(&self) -> u16 {
        self.port
    }

    fn protocol_version(&self) -> i32 {
        self.protocol_version
    }

    fn minecraft_version(&self) -> &str {
        &self.minecraft_version
    }

    fn auth_type(&self) -> AuthType {
        self.auth_type
    }

    fn resolve_srv(&self) -> bool {
        self.resolve_srv
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_auth_type_from_name() {
        assert_eq!(AuthType::from_name("online"), AuthType::Online);
        assert_eq!(AuthType::from_name("OFFLINE"), AuthType::Offline);
        assert_eq!(AuthType::from_name("floodgate"), AuthType::Floodgate);
        assert_eq!(AuthType::from_name("unknown"), AuthType::Online);
    }

    #[test]
    fn test_remote_server() {
        let server = DefaultRemoteServer::new("mc.example.com", 25565)
            .with_auth_type(AuthType::Offline)
            .with_resolve_srv(true);

        assert_eq!(server.address(), "mc.example.com");
        assert_eq!(server.port(), 25565);
        assert_eq!(server.auth_type(), AuthType::Offline);
        assert!(server.resolve_srv());
    }
}
