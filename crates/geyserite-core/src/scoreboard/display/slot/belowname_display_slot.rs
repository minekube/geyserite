//! Ported from: org/geysermc/geyser/scoreboard/display/slot/BelownameDisplaySlot.java

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use geyserite_protocol_java::packets::clientbound::NumberFormat;
use serde_json::Value;

use super::display_slot::SlotContext;
use crate::entity::{send_dirty_entity_data, PlayerEntity, PlayerListing};
use crate::scoreboard::display::score::BelownameDisplayScore;
use crate::scoreboard::{Ids, Objective, ScoreReference, UpdateType};
use crate::session::GeyserSession;
use crate::text::chat_decoration::chat_style;
use crate::text::RESET;
use crate::translator::text::{convert_message, convert_message_raw};
use crate::translator::text_budget::TextBudget;

/// Shows a text below the name of every player, even of those without a score. A change of the
/// objective affects all of them, a change of a score only one. Java also knows the text of those who
/// are only in the player list. Here they get it with their entity, before it is spawned.
#[derive(Default)]
pub struct BelownameDisplaySlot {
    /// By the id of the player
    scores: HashMap<u64, BelownameDisplayScore>,
}

impl BelownameDisplaySlot {
    pub fn render(&mut self, update_type: UpdateType, context: &mut SlotContext) {
        if update_type == UpdateType::Add {
            for player in all_players(context.session) {
                self.player_registered(context, &player);
            }
            return;
        }

        let mut updated = HashSet::new();
        for (id, score) in &mut self.scores {
            if !score.should_update() {
                continue;
            }
            updated.insert(*id);
            if score.reference.is_removed() {
                set_text(context, &score.player, None);
            } else {
                score.mark_updated();
                set_text(context, &score.player, Some(&score.reference));
            }
        }

        if update_type == UpdateType::Update {
            for player in all_players(context.session) {
                if !updated.contains(&player.geyser_id()) {
                    set_text(context, &player, score_of(context.objective, &player));
                }
            }
        }
    }

    pub fn add_score(&mut self, session: &GeyserSession, reference: &Arc<ScoreReference>, ids: &mut Ids) {
        let players = all_players(session);
        for player in players.into_iter().filter(|player| player.listing().username() == Some(reference.name())) {
            // As in Java each of them has an id, even though nobody sees it
            ids.next_display();
            self.scores.insert(player.geyser_id(), BelownameDisplayScore::new(player, reference.clone()));
        }
    }

    pub fn player_registered(&mut self, context: &mut SlotContext, player: &Arc<PlayerEntity>) {
        let reference = score_of(context.objective, player);
        set_text(context, player, reference);
        if let Some(reference) = reference {
            context.ids.next_display();
            let mut score = BelownameDisplayScore::new(player.clone(), reference.clone());
            score.mark_updated();
            self.scores.insert(player.geyser_id(), score);
        }
    }

    pub fn player_removed(&mut self, player: &PlayerListing) {
        self.scores.remove(&player.geyser_id());
    }
}

/// Clears the text of all players.
pub fn clear(session: &GeyserSession) {
    for player in all_players(session) {
        player.set_below_name_text(None);
        send_dirty_entity_data(session, player.as_ref());
    }
}

fn all_players(session: &GeyserSession) -> Vec<Arc<PlayerEntity>> {
    session.entity_cache().read().all_player_entities()
}

fn score_of<'a>(objective: &'a Objective, player: &PlayerEntity) -> Option<&'a Arc<ScoreReference>> {
    objective.score(&player.username()?)
}

fn set_text(context: &SlotContext, player: &PlayerEntity, reference: Option<&Arc<ScoreReference>>) {
    let text = below_name_text(context.objective, reference, &context.session.locale());
    player.set_below_name_text(Some(&text));
    send_dirty_entity_data(context.session, player);
}

fn below_name_text(objective: &Objective, reference: Option<&Arc<ScoreReference>>, locale: &str) -> String {
    // Java shows a score of 0 for a player that doesn't have one
    let score = reference.map_or(0, |reference| reference.score());
    let number_format = reference.and_then(|reference| reference.number_format());
    let number = match number_format.as_ref().or(objective.number_format()) {
        None => score.to_string(),
        Some(NumberFormat::Blank) => String::new(),
        Some(NumberFormat::Fixed(text)) => TextBudget::NAME.run(|| convert_message_raw(text, locale)),
        Some(NumberFormat::Styled(style)) => {
            let mut component = chat_style(style);
            component.insert("text".to_string(), score.to_string().into());
            convert_message(&Value::Object(component).to_string(), locale)
        }
    };
    format!("{number} {RESET}{}", objective.display_name())
}
