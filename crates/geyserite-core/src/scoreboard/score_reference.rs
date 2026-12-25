//! A score of an objective, shared by all slots that display it.
//!
//! Ported from: org/geysermc/geyser/scoreboard/ScoreReference.java

use geyserite_protocol_java::packets::clientbound::NumberFormat;
use parking_lot::RwLock;

use super::{Ids, LAST_UPDATE_DEFAULT, LAST_UPDATE_REMOVE};
use crate::translator::text::convert_message_raw;

pub struct ScoreReference {
    name: String,
    state: RwLock<State>,
}

struct State {
    score: i32,
    display_name: Option<String>,
    number_format: Option<NumberFormat>,
    last_update: i64,
}

impl ScoreReference {
    pub fn new(
        name: &str,
        score: i32,
        display_name: Option<&str>,
        number_format: Option<NumberFormat>,
        locale: &str,
    ) -> Self {
        let display_name = display_name.map(|name| convert_message_raw(name, locale));
        let state = State { score, display_name, number_format, last_update: LAST_UPDATE_DEFAULT };
        Self { name: name.to_string(), state: RwLock::new(state) }
    }

    pub fn update_properties(
        &self,
        score: i32,
        display_name: Option<&str>,
        number_format: Option<NumberFormat>,
        locale: &str,
        ids: &mut Ids,
    ) {
        let display_name = display_name.map(|name| convert_message_raw(name, locale));
        let mut state = self.state.write();
        if state.score == score && state.display_name == display_name && state.number_format == number_format {
            return;
        }
        state.score = score;
        state.display_name = display_name;
        state.number_format = number_format;
        drop(state);
        self.mark_changed(ids);
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether the score is left out of the sidebar. The other slots do show it.
    pub fn hidden(&self) -> bool {
        self.name.starts_with('#')
    }

    pub fn score(&self) -> i32 {
        self.state.read().score
    }

    pub fn display_name(&self) -> Option<String> {
        self.state.read().display_name.clone()
    }

    pub fn number_format(&self) -> Option<NumberFormat> {
        self.state.read().number_format.clone()
    }

    pub fn last_update(&self) -> i64 {
        self.state.read().last_update
    }

    pub fn is_removed(&self) -> bool {
        self.last_update() == LAST_UPDATE_REMOVE
    }

    pub fn mark_changed(&self, ids: &mut Ids) {
        let mut state = self.state.write();
        if state.last_update != LAST_UPDATE_REMOVE {
            state.last_update = ids.next_update();
        }
    }

    pub fn mark_deleted(&self) {
        self.state.write().last_update = LAST_UPDATE_REMOVE;
    }
}
