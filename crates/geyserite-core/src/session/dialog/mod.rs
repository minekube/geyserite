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
pub use input::{DialogInput, DialogInputType, ParsedInputs};
pub use manager::DialogManager;
