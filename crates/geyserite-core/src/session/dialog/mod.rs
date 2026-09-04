//! Dialog system for server-side dialogs
//!
//! Ported from: org/geysermc/geyser/session/dialog/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/session/dialog
//!
//! This module implements Java 1.21+ server-side dialogs.

mod action;
mod built_in;
mod button;
mod dialog;
mod holder;
mod input;
mod manager;

pub use action::{DialogAction, CommandAction};
pub use built_in::BuiltInDialog;
pub use button::DialogButton;
pub use dialog::{AfterAction, Dialog, DialogType};
pub use holder::DialogHolder;
#[cfg(test)]
pub(crate) use action::log_inline_dialog_unsupported;
#[cfg(test)]
pub(crate) use manager::{log_opening_dialog, log_unavailable_dialog_key};
#[cfg(test)]
pub(crate) use holder::{log_command_confirmation, log_dialog_form, log_url_form};
pub use input::{DialogInput, DialogInputType, ParsedInputs};
pub use manager::DialogManager;
