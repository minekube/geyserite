//! Ported from: org/geysermc/geyser/scoreboard/display/slot/PlayerlistDisplaySlot.java

use std::collections::BTreeMap;
use std::sync::Arc;

use bedrock_protocol_rs::packet::ScoreInfo;

use super::display_slot::SlotContext;
use crate::entity::PlayerEntity;
use crate::scoreboard::display::score::PlayerlistDisplayScore;
use crate::scoreboard::{Ids, ScoreReference, UpdateType};
use crate::session::GeyserSession;

/// Shows the scores of the players that are online, with other entries it'd be too cluttered.
#[derive(Default)]
pub struct PlayerlistDisplaySlot {
    /// By the id of the player
    scores: BTreeMap<u64, PlayerlistDisplayScore>,
    /// The scores of players that left
    removed_scores: Vec<PlayerlistDisplayScore>,
}

impl PlayerlistDisplaySlot {
    pub fn new(context: &mut SlotContext) -> Self {
        let mut slot = Self::default();
        let session = context.session;
        slot.player_registered(context, &session.username(), session.player_entity().geyser_id());
        let players = session.entity_cache().read().all_player_entities();
        for player in players {
            slot.player_registered(context, &player.username().unwrap_or_default(), player.geyser_id());
        }
        slot
    }

    pub fn render(
        &mut self,
        update_type: UpdateType,
        objective_id: &str,
        added: &mut Vec<ScoreInfo>,
        removed: &mut Vec<ScoreInfo>,
    ) {
        let objective_nothing = update_type == UpdateType::Nothing;

        // The scores of an objective that is added again are gone already
        for score in std::mem::take(&mut self.removed_scores) {
            if objective_nothing {
                removed.extend(score.sent().map(removal));
            }
        }

        self.scores.retain(|_, score| {
            if score.reference_removed() {
                // It was never sent if it was added since the last update
                removed.extend(score.sent().map(removal));
                return false;
            }

            let existed = score.sent().is_some();
            let updated = score.should_update();
            if updated {
                score.update(objective_id);
            }
            if updated || !objective_nothing {
                added.extend(score.sent().cloned());
            }
            // The client doesn't update existing scores: MCPE-143063
            if updated && existed && objective_nothing {
                removed.extend(score.sent().map(removal));
            }
            true
        });
    }

    pub fn add_score(&mut self, session: &GeyserSession, reference: &Arc<ScoreReference>, ids: &mut Ids) {
        // Names don't have to be unique
        let players = session.entity_cache().read().get_players_by_name(reference.name());
        let own_id = (session.username() == reference.name()).then(|| session.player_entity().geyser_id());
        for id in players.iter().map(|player| player.geyser_id()).chain(own_id) {
            self.scores.insert(id, PlayerlistDisplayScore::new(ids.next_display(), id, reference.clone()));
        }
    }

    pub fn player_registered(&mut self, context: &mut SlotContext, name: &str, id: u64) {
        if let Some(reference) = context.objective.score(name) {
            let score = PlayerlistDisplayScore::new(context.ids.next_display(), id, reference.clone());
            self.scores.insert(id, score);
        }
    }

    pub fn player_removed(&mut self, player: &PlayerEntity) {
        self.removed_scores.extend(self.scores.remove(&player.geyser_id()));
    }
}

fn removal(sent: &ScoreInfo) -> ScoreInfo {
    ScoreInfo::for_removal(sent.scoreboard_id, sent.objective_id.clone(), 0)
}
