//! External signaling: a provider that hands players a way to this server, instead of players
//! signaling with the server itself.
//!
//! The host registers with the provider and keeps telling it how players reach the host. The
//! provider answers a player's offer on its own and seals what the host has to know about the
//! player into the ICE credentials, so the player's first packet is all that arrives here.
//!
//! No Java counterpart: the files of this module name theirs, here are only their common pieces.

mod admission;
mod announcer;
mod assisted;
mod client;
mod connectivity;
mod contract;
mod control;
mod crypto;
mod diagnostics;
mod endpoints;
mod exchange;
mod failure;
#[cfg(any(test, feature = "test-utils"))]
#[expect(clippy::disallowed_methods, clippy::unwrap_used, reason = "only for tests")]
pub mod fake_provider;
mod heartbeat;
mod helper;
mod host;
mod host_identity;
#[cfg(any(test, feature = "test-utils"))]
#[cfg_attr(not(test), expect(dead_code, reason = "tests of other crates only need a part of it"))]
#[expect(clippy::unwrap_used, reason = "only for tests")]
mod issuing;
mod log;
mod operator;
mod origin;
mod outcomes;
mod profile;
mod publisher;
mod registration;
mod settings;
mod state_store;
#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;
mod websocket;

pub use client::{Client, Observation, Observe, PublishedEndpoints, Registering, Registration};
pub use contract::ListedStatus;
pub use failure::{Failure, Refusal};
pub use log::LogSink;
pub use operator::OperatorAction;
pub use outcomes::GameOutcome;
pub use profile::Family;
pub use settings::{BedrockProtocols, Location, Settings, Software};
pub use state_store::StateStore;

/// Milliseconds since 1970, by this machine's clock.
fn unix_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}
