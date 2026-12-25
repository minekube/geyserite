//! A button of a dialog
//!
//! Ported from: org/geysermc/geyser/session/dialog/DialogButton.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/dialog/DialogButton.java

use crate::session::GeyserSession;
use crate::translator::text::convert_lenient_nbt_message;
use crate::util::nbt_map::{Compound, NbtMapExt};

use super::action::DialogAction;

#[derive(Clone)]
pub struct DialogButton {
    pub label: String,
    pub action: Option<DialogAction>,
}

impl DialogButton {
    pub fn read(session: &GeyserSession, map: &Compound) -> Result<Self, &'static str> {
        Ok(Self {
            label: convert_lenient_nbt_message(map.get("label"), &session.locale()),
            action: map.compound("action").map(DialogAction::read).transpose()?.flatten(),
        })
    }

    pub fn read_list<'a>(
        session: &GeyserSession,
        maps: impl Iterator<Item = &'a Compound>,
    ) -> Result<Vec<Self>, &'static str> {
        maps.map(|map| Self::read(session, map)).collect()
    }
}
