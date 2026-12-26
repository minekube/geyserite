//! Session management
//!
//! Ported from: org/geysermc/geyser/session/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/session

pub mod cache;
pub(crate) mod camera;
pub mod command_names;
mod connection;
pub mod dialog;
mod entity_data;
pub(crate) mod event_loop;
pub mod form;
pub mod geyser_session_adapter;
mod inventory;
pub mod lifecycle;
mod manager;
pub mod pending_auth;
mod movement;
#[expect(clippy::module_inception, reason = "as GeyserSession in the package session of Java")]
mod session;
pub mod session_disconnect_listener;
mod slow_client;
pub(crate) mod waiting_budget;
mod toast;
mod world;

pub use connection::SessionConnection;
pub use manager::SessionManager;
pub use pending_auth::{AuthenticationTask, PendingMicrosoftAuthentication};
// MsaDeviceCode is now in auth::microsoft
pub use crate::auth::microsoft::MsaDeviceCode;
pub use session::{EntityRef, GeyserSession};
#[cfg(test)]
pub(crate) use session::listener_for_test;
#[cfg(test)]
pub(crate) use session::{log_command_delivery, log_sent_chat_message};

