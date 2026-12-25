//! What the Java server says about itself in the server list.

mod geyser_ping_info;
mod legacy_ping_passthrough;

pub use geyser_ping_info::{GeyserPingInfo, Players};
pub use legacy_ping_passthrough::GeyserLegacyPingPassthrough;
