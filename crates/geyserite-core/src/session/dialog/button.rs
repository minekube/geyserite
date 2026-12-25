//! A button of a dialog
//!
//! Ported from: org/geysermc/geyser/session/dialog/DialogButton.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/dialog/DialogButton.java

use nbtx::Value;
use serde_json::Value as Component;

use super::action::DialogAction;
use super::dialog::component;
use crate::util::nbt_map::Compound;

#[derive(Debug, Clone)]
pub struct DialogButton {
    pub label: Component,
    pub action: Option<DialogAction>,
}

impl DialogButton {
    /// Reads the button with this name, if there is one.
    pub(super) fn read(map: &Compound, key: &str) -> Result<Option<Self>, String> {
        match map.get(key) {
            Some(Value::Compound(button)) => Self::from_map(button).map(Some),
            _ => Ok(None),
        }
    }

    pub(super) fn from_map(map: &Compound) -> Result<Self, String> {
        Ok(Self { label: component(map, "label"), action: DialogAction::read(map.get("action"))? })
    }
}
