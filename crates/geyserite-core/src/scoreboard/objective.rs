//! Ported from: org/geysermc/geyser/scoreboard/Objective.java

use std::collections::BTreeMap;
use std::sync::Arc;

use geyserite_protocol_java::packets::clientbound::{NumberFormat, ScoreType};

use super::display::slot::SlotHandle;
use super::{Ids, ScoreReference};
use crate::translator::text::convert_message_raw;
use crate::translator::text_budget::TextBudget;

#[derive(Default)]
pub struct Objective {
    display_name: String,
    score_type: Option<ScoreType>,
    number_format: Option<NumberFormat>,
    scores: BTreeMap<Arc<str>, Arc<ScoreReference>>,
    active_slots: Vec<SlotHandle>,
}

impl Objective {
    /// Returns whether the objective itself has to be sent again.
    pub fn update_properties(
        &mut self,
        display_name: &str,
        score_type: ScoreType,
        number_format: Option<NumberFormat>,
        locale: &str,
        ids: &mut Ids,
    ) -> bool {
        // Bedrock formats the name of an objective
        let display_name = TextBudget::NAME.run(|| convert_message_raw(display_name, locale)).replace('%', "%%");
        let changed = self.display_name != display_name || self.score_type != Some(score_type);
        self.display_name = display_name;
        self.score_type = Some(score_type);

        if self.number_format != number_format {
            self.number_format = number_format;
            for score in self.scores.values() {
                if score.number_format().is_none() {
                    score.mark_changed(ids);
                }
            }
        }
        changed
    }

    /// Returns the score if it's a new one.
    pub fn set_score(
        &mut self,
        name: &str,
        score: i32,
        display_name: Option<&str>,
        number_format: Option<NumberFormat>,
        locale: &str,
        ids: &mut Ids,
    ) -> Option<Arc<ScoreReference>> {
        if let Some(stored) = self.scores.get(name) {
            stored.update_properties(score, display_name, number_format, locale, ids);
            return None;
        }
        let name = Arc::<str>::from(name);
        let reference = Arc::new(ScoreReference::new(name.clone(), score, display_name, number_format, locale));
        self.scores.insert(name, reference.clone());
        Some(reference)
    }

    pub fn remove_score(&mut self, name: &str) {
        if let Some(score) = self.scores.remove(name) {
            score.mark_deleted();
        }
    }

    pub fn display_name(&self) -> &str {
        &self.display_name
    }

    pub fn number_format(&self) -> Option<&NumberFormat> {
        self.number_format.as_ref()
    }

    pub fn score(&self, name: &str) -> Option<&Arc<ScoreReference>> {
        self.scores.get(name)
    }

    pub fn scores(&self) -> impl Iterator<Item = &Arc<ScoreReference>> {
        self.scores.values()
    }

    /// Whether the objective was displayed, and wasn't cleared from its slot since then.
    pub fn has_display_slot(&self) -> bool {
        !self.active_slots.is_empty()
    }

    pub fn active_slots(&self) -> &[SlotHandle] {
        &self.active_slots
    }

    pub fn add_display_slot(&mut self, slot: SlotHandle) {
        self.active_slots.push(slot);
    }

    pub fn remove_display_slot(&mut self, slot: &SlotHandle) {
        self.active_slots.retain(|active| active != slot);
    }
}
