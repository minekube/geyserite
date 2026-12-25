//! Dialogs of the Java server, shown as forms

mod action;
mod built_in;
mod button;
mod dialog;
mod holder;
mod input;
mod manager;

pub use built_in::BuiltInDialog;
pub use dialog::{dialogs_with_tag, Dialog};
pub use manager::DialogManager;
