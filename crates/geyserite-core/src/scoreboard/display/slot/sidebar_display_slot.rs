//! Ported from: org/geysermc/geyser/scoreboard/display/slot/SidebarDisplaySlot.java

use std::cmp::Reverse;
use std::collections::HashSet;
use std::sync::Arc;

use bedrock_protocol_rs::packet::ScoreInfo;

use super::display_slot::SlotContext;
use crate::scoreboard::display::score::SidebarDisplayScore;
use crate::scoreboard::{ScoreReference, Team, UpdateType};
use crate::text::color_display_order;

/// Java doesn't show more, and Bedrock lags with too many
const SCORE_DISPLAY_LIMIT: usize = 15;

#[derive(Default)]
pub struct SidebarDisplaySlot {
    /// The lines from top to bottom
    scores: Vec<SidebarDisplayScore>,
}

impl SidebarDisplaySlot {
    pub fn render(
        &mut self,
        update_type: UpdateType,
        objective_id: &str,
        context: &mut SlotContext,
        added: &mut Vec<ScoreInfo>,
        removed: &mut Vec<ScoreInfo>,
    ) {
        self.select_scores(context, removed);
        self.order_same_scores();

        let objective_nothing = update_type == UpdateType::Nothing;
        let locale = context.session.locale();
        for score in &mut self.scores {
            // Entities are mostly removed from teams without notifying the scores
            if score.team().is_some_and(|team| team.is_removed() || !team.has_entity(score.name())) {
                score.set_team(None);
            }

            let existed = score.sent().is_some();
            let updated = score.should_update();
            if updated {
                score.update(context.objective, objective_id, &locale);
            }
            if updated || !objective_nothing {
                added.extend(score.sent().cloned());
            }
            // The client doesn't update the names of existing scores: MCPE-143063
            if updated && existed && objective_nothing && !score.only_score_value_changed() {
                removed.extend(score.sent().map(removal));
            }
        }
    }

    /// Finds the scores that are displayed now. Scores that already were are kept.
    fn select_scores(&mut self, context: &mut SlotContext, removed: &mut Vec<ScoreInfo>) {
        let mut references: Vec<_> = context.objective.scores().filter(|score| !score.hidden()).collect();
        references.sort_by_cached_key(|score| (Reverse(score.score()), case_insensitive(score)));
        references.truncate(SCORE_DISPLAY_LIMIT);

        let mut previous = std::mem::take(&mut self.scores);
        for reference in references {
            let index = previous.iter().position(|score| score.name() == reference.name());
            let score = match index {
                Some(index) => previous.remove(index),
                None => {
                    let team = context.player_to_team.get(reference.name()).cloned();
                    SidebarDisplayScore::new(context.ids.next_display(), reference.clone(), team)
                }
            };
            self.scores.push(score);
        }
        removed.extend(previous.iter().filter_map(SidebarDisplayScore::sent).map(removal));
    }

    /// Bedrock sorts lines with the same score by name, so those get a prefix that isn't visible.
    fn order_same_scores(&mut self) {
        for group in self.scores.chunk_by_mut(|a, b| a.score() == b.score()) {
            let is_alone = group.len() == 1;
            for (index, score) in group.iter_mut().enumerate() {
                score.set_order((!is_alone).then(|| color_display_order(index)));
            }
        }
    }

    pub fn set_team_for(&mut self, team: &Arc<Team>, names: &HashSet<String>) {
        for score in &mut self.scores {
            if names.contains(score.name()) {
                score.set_team(Some(team.clone()));
            }
        }
    }
}

fn removal(sent: &ScoreInfo) -> ScoreInfo {
    ScoreInfo::for_removal(sent.scoreboard_id, sent.objective_id.clone(), 0)
}

/// The key that sorts names like `String.CASE_INSENSITIVE_ORDER`, which only knows the cases that
/// are a single character long.
fn case_insensitive(score: &Arc<ScoreReference>) -> String {
    fn single(mut mapped: impl Iterator<Item = char>, original: char) -> char {
        match (mapped.next(), mapped.next()) {
            (Some(mapped), None) => mapped,
            _ => original,
        }
    }
    let upper = score.name().chars().map(|char| single(char.to_uppercase(), char));
    upper.map(|char| single(char.to_lowercase(), char)).collect()
}
