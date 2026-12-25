//! Which packets a connection to a Java server understands at the moment
//!
//! Ported from: org/geysermc/geyser/api/network/JavaState.java
//! Ported from: org/geysermc/geyser/api/network/ProtocolState.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/network/JavaState.java

use std::fmt;

/// The state of a Java connection. Every state has packets and packet ids of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProtocolState {
    Handshake,
    Game,
    Status,
    Login,
    Configuration,
}

impl fmt::Display for ProtocolState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Handshake => "HANDSHAKE",
            Self::Game => "GAME",
            Self::Status => "STATUS",
            Self::Login => "LOGIN",
            Self::Configuration => "CONFIGURATION",
        })
    }
}

/// The states of a Java connection in both directions
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JavaState {
    pub inbound: ProtocolState,
    pub outbound: ProtocolState,
}
