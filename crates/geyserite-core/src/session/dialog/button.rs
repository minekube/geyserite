//! A button of a dialog
//!
//! Ported from: org/geysermc/geyser/session/dialog/DialogButton.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/dialog/DialogButton.java

use crate::session::cache::RegistryCache;
use crate::util::nbt_map::{Compound, NbtMapExt};

use super::action::DialogAction;
use super::component;

#[derive(Clone)]
pub struct DialogButton {
    /// A component in JSON
    pub label: String,
    pub action: Option<DialogAction>,
}

impl DialogButton {
    pub fn read(registries: &RegistryCache, map: &Compound) -> Result<Self, &'static str> {
        Ok(Self {
            label: component(map.get("label"))?,
            action: match map.compound("action") {
                Some(action) => DialogAction::read(registries, action)?,
                None => None,
            },
        })
    }

    pub fn read_list<'a>(
        registries: &RegistryCache,
        maps: impl Iterator<Item = &'a Compound>,
    ) -> Result<Vec<Self>, &'static str> {
        maps.map(|map| Self::read(registries, map)).collect()
    }
}
