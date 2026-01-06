//! Protocol codec for Java protocol
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/codec/PacketCodec.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/codec/PacketCodec.java
//!
//! This module provides version-specific packet codecs with state-based registries.
//! Each protocol version has its own codec with packets registered in the correct order.

use std::collections::HashMap;

use crate::registry::{MinecraftPacketRegistryBuilder, PacketRegistry};
use crate::state::ProtocolState;

/// Protocol codec holding version info and state-based packet registries
///
/// Based on MCProtocolLib's PacketCodec class.
pub struct ProtocolCodec {
    /// Protocol version number (e.g., 774 for 1.21.4)
    protocol_version: i32,
    /// Minecraft version string (e.g., "1.21.4")
    minecraft_version: String,
    /// State-specific packet registries
    state_protocols: HashMap<ProtocolState, PacketRegistry>,
}

impl ProtocolCodec {
    /// Create a new builder for constructing a ProtocolCodec
    pub fn builder() -> ProtocolCodecBuilder {
        ProtocolCodecBuilder::new()
    }

    /// Get the protocol version number
    pub fn protocol_version(&self) -> i32 {
        self.protocol_version
    }

    /// Get the Minecraft version string
    pub fn minecraft_version(&self) -> &str {
        &self.minecraft_version
    }

    /// Get the packet registry for a specific protocol state
    pub fn get_registry(&self, state: ProtocolState) -> Option<&PacketRegistry> {
        self.state_protocols.get(&state)
    }

    /// Check if this codec supports a protocol state
    pub fn supports_state(&self, state: ProtocolState) -> bool {
        self.state_protocols.contains_key(&state)
    }
}

/// Builder for ProtocolCodec
pub struct ProtocolCodecBuilder {
    protocol_version: i32,
    minecraft_version: String,
    state_protocols: HashMap<ProtocolState, PacketRegistry>,
}

impl ProtocolCodecBuilder {
    /// Create a new builder
    pub fn new() -> Self {
        Self {
            protocol_version: -1,
            minecraft_version: String::new(),
            state_protocols: HashMap::new(),
        }
    }

    /// Set the protocol version
    pub fn protocol_version(mut self, version: i32) -> Self {
        self.protocol_version = version;
        self
    }

    /// Set the Minecraft version string
    pub fn minecraft_version(mut self, version: impl Into<String>) -> Self {
        self.minecraft_version = version.into();
        self
    }

    /// Add a state with its packet registry
    pub fn state(mut self, state: ProtocolState, registry: MinecraftPacketRegistryBuilder) -> Self {
        self.state_protocols.insert(state, registry.build());
        self
    }

    /// Build the ProtocolCodec
    pub fn build(self) -> ProtocolCodec {
        ProtocolCodec {
            protocol_version: self.protocol_version,
            minecraft_version: self.minecraft_version,
            state_protocols: self.state_protocols,
        }
    }
}

impl Default for ProtocolCodecBuilder {
    fn default() -> Self {
        Self::new()
    }
}
