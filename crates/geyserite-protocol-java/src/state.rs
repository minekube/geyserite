//! Protocol state management
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/ProtocolState.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/ProtocolState.java
//!
//! The Java protocol has distinct states that determine which packets are valid.

/// Protocol states in the Java Edition protocol
///
/// Each state has a different set of valid packets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[derive(Default)]
pub enum ProtocolState {
    /// Initial state - handshake packet only
    #[default]
    Handshake,
    /// Status request (server list ping)
    Status,
    /// Login flow - authentication and encryption
    Login,
    /// Configuration phase (1.20.2+) - registry data exchange
    Configuration,
    /// Main gameplay state
    Game,
}

impl ProtocolState {
    /// Get the protocol ID for this state (used in handshake)
    pub fn id(&self) -> i32 {
        match self {
            ProtocolState::Handshake => -1,
            ProtocolState::Status => 1,
            ProtocolState::Login => 2,
            ProtocolState::Configuration => 3,
            ProtocolState::Game => 0,
        }
    }
}

