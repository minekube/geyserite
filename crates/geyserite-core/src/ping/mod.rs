//! Ping passthrough implementations
//!
//! Ported from: org/geysermc/geyser/ping/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/ping

pub mod geyser_ping_passthrough;
pub mod legacy_ping_passthrough;

pub use geyser_ping_passthrough::{IGeyserPingPassthrough, PingInfo, Players};
pub use legacy_ping_passthrough::GeyserLegacyPingPassthrough;
