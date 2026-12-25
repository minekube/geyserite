//! The dialogs of Java servers, shown as Bedrock forms

mod action;
mod built_in;
mod button;
#[allow(clippy::module_inception)]
mod dialog;
mod holder;
mod input;
mod manager;
#[cfg(test)]
mod tests;

pub use action::DialogAction;
pub use built_in::BuiltInDialog;
pub use button::DialogButton;
pub(crate) use dialog::tagged_dialogs;
pub use dialog::{AfterAction, Dialog, DialogReference};
pub use holder::DialogHolder;
pub use input::{DialogInput, ParsedInputs};
pub use manager::DialogManager;
