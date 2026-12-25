//! External signaling: a provider that hands players a way to this server, instead of players
//! signaling with the server itself.
//!
//! The host registers with the provider and keeps telling it how players reach the host. The
//! provider answers a player's offer on its own and seals what the host has to know about the
//! player into the ICE credentials, so the player's first packet is all that arrives here.

mod admission;
mod announcer;
mod assisted;
mod connectivity;
mod contract;
mod control;
mod crypto;
mod diagnostics;
mod endpoints;
mod host;
mod host_identity;
mod log;
mod origin;
mod profile;
mod publisher;
mod state_store;
#[cfg(test)]
mod testing;

pub use contract::ListedStatus;
pub use log::LogSink;
pub use profile::Family;
pub use state_store::StateStore;

/// Milliseconds since 1970, by this machine's clock.
fn unix_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}
