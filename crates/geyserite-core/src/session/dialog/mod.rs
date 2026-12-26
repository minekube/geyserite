//! Dialogs of the Java server, shown as forms
//!
//! No Java counterpart: this file only has what the ported ones share.

mod action;
mod built_in;
mod button;
#[expect(clippy::module_inception, reason = "the class of Java has the same name as its package")]
mod dialog;
mod holder;
mod input;
mod manager;
#[cfg(test)]
mod tests;

pub use built_in::BuiltInDialog;
pub use dialog::Dialog;
pub use manager::DialogManager;

use crate::translator::text::component_from_nbt_tag;

/// The JSON of a component, which is translated when the player sees it
///
/// Ported from: `MessageTranslator.componentFromNbtTag`, as org/geysermc/geyser/session/dialog/Dialog.java uses it
fn component(tag: Option<&nbtx::Value>) -> Result<String, &'static str> {
    component_from_nbt_tag(tag).map_err(|_| "a text of it isn't a component")
}
