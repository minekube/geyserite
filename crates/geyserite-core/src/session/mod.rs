//! Session management
//!
//! Ported from: org/geysermc/geyser/session/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/session

pub mod auth;
pub mod cache;
pub mod dialog;
pub mod geyser_session_adapter;
mod inventory;
pub mod lifecycle;
mod manager;
pub mod pending_auth;
mod session;
pub mod session_disconnect_listener;
mod world;

pub use manager::SessionManager;
pub use pending_auth::{AuthenticationTask, PendingMicrosoftAuthentication};
// MsaDeviceCode is now in auth::microsoft
pub use crate::auth::microsoft::MsaDeviceCode;
pub use session::{
    CustomFormElement, EntityRef, FormButton, FormButtonImage, GeyserSession,
    TeleportCache, TeleportType,
};
#[cfg(test)]
pub(crate) use session::{log_command_delivery, log_sent_chat_message};

// Re-export dialog types for convenience
pub use dialog::{
    AfterAction, BuiltInDialog, CommandAction, Dialog, DialogAction, DialogButton,
    DialogHolder, DialogInput, DialogInputType, DialogManager, DialogType, ParsedInputs,
};
