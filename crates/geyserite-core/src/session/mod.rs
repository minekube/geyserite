//! Session management
//!
//! Ported from: org/geysermc/geyser/session/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/session

pub mod auth;
pub mod cache;
pub mod dialog;
mod manager;
pub mod pending_auth;
mod session;

pub use manager::SessionManager;
pub use pending_auth::{
    AuthenticationResult, AuthenticationTask, AuthTaskState,
    PendingMicrosoftAuthentication,
};
// MsaDeviceCode is now in auth::microsoft
pub use crate::auth::microsoft::MsaDeviceCode;
pub use session::{CustomFormElement, FormButton, FormButtonImage, GeyserSession, InventoryHolderRef};

// Re-export dialog types for convenience
pub use dialog::{
    AfterAction, BuiltInDialog, CommandAction, Dialog, DialogAction, DialogButton,
    DialogHolder, DialogInput, DialogInputType, DialogManager, DialogType, ParsedInputs,
};
