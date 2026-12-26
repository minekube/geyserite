//! Ported from: org/geysermc/geyser/scoreboard/display/slot/DisplaySlot.java

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use bedrock_protocol_rs::packet::{RemoveObjectivePacket, ScoreInfo, SetDisplayObjectivePacket};
use geyserite_protocol_java::packets::clientbound::ScoreboardPosition;

use super::belowname_display_slot::{self, BelownameDisplaySlot};
use super::playerlist_display_slot::PlayerlistDisplaySlot;
use super::sidebar_display_slot::SidebarDisplaySlot;
use crate::entity::{PlayerEntity, PlayerListing};
use crate::scoreboard::{Ids, Name, Objective, ScoreReference, Team, UpdateType};
use crate::session::GeyserSession;

/// What a slot needs to know of the scoreboard
pub struct SlotContext<'a> {
    pub session: &'a GeyserSession,
    /// The objective that the slot displays
    pub objective: &'a Objective,
    pub ids: &'a mut Ids,
    pub player_to_team: &'a HashMap<Name, Arc<Team>>,
}

/// Identifies a slot. An objective can be displayed more than once, and the slots don't contain
/// the same scores. So each one is an objective of its own on Bedrock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotHandle {
    objective_id: String,
    position: ScoreboardPosition,
}

impl SlotHandle {
    pub fn new(id: i64, position: ScoreboardPosition) -> Self {
        Self { objective_id: id.to_string(), position }
    }

    pub fn objective_id(&self) -> &str {
        &self.objective_id
    }

    pub fn position(&self) -> ScoreboardPosition {
        self.position
    }

    /// Clears what Bedrock displays for the slot.
    pub fn remove(&self, session: &GeyserSession) {
        if self.position == ScoreboardPosition::BelowName {
            belowname_display_slot::clear(session);
        } else {
            session.send_packet(&RemoveObjectivePacket::new(&self.objective_id));
        }
    }
}

enum Scores {
    PlayerList(PlayerlistDisplaySlot),
    Sidebar(SidebarDisplaySlot),
    BelowName(BelownameDisplaySlot),
}

/// An objective that is displayed at a position
pub struct DisplaySlot {
    handle: SlotHandle,
    objective: String,
    update_type: UpdateType,
    scores: Scores,
}

impl DisplaySlot {
    pub fn new(handle: SlotHandle, objective: &str, context: &mut SlotContext) -> Self {
        let scores = match handle.position {
            ScoreboardPosition::PlayerList => Scores::PlayerList(PlayerlistDisplaySlot::new(context)),
            ScoreboardPosition::BelowName => Scores::BelowName(BelownameDisplaySlot::default()),
            _ => Scores::Sidebar(SidebarDisplaySlot::default()),
        };
        Self { handle, objective: objective.to_string(), update_type: UpdateType::Add, scores }
    }

    pub fn handle(&self) -> &SlotHandle {
        &self.handle
    }

    /// The Java name of the objective
    pub fn objective(&self) -> &str {
        &self.objective
    }

    pub fn mark_needs_update(&mut self) {
        if self.update_type == UpdateType::Nothing {
            self.update_type = UpdateType::Update;
        }
    }

    /// Something else is displayed on Bedrock now, so the objective has to be sent like a new one.
    pub fn mark_needs_add(&mut self) {
        self.update_type = UpdateType::Add;
    }

    /// Collects the changed scores, and sends the objective if that has changed.
    pub fn render(
        &mut self,
        context: &mut SlotContext,
        added: &mut Vec<ScoreInfo>,
        removed: &mut Vec<ScoreInfo>,
    ) {
        let update_type = std::mem::replace(&mut self.update_type, UpdateType::Nothing);
        let objective_id = &self.handle.objective_id;
        let position = match &mut self.scores {
            // This isn't an objective on Bedrock
            Scores::BelowName(slot) => return slot.render(update_type, context),
            Scores::PlayerList(slot) => {
                slot.render(update_type, objective_id, added, removed);
                "list"
            }
            Scores::Sidebar(slot) => {
                slot.render(update_type, objective_id, context, added, removed);
                "sidebar"
            }
        };

        if update_type == UpdateType::Update {
            context.session.send_packet(&RemoveObjectivePacket::new(objective_id));
        }
        if update_type != UpdateType::Nothing {
            let name = context.objective.display_name();
            const DESCENDING: i32 = 1;
            let packet = SetDisplayObjectivePacket::new(position, objective_id, name, "dummy", DESCENDING);
            context.session.send_packet(&packet);
        }
    }

    pub fn add_score(&mut self, session: &GeyserSession, reference: &Arc<ScoreReference>, ids: &mut Ids) {
        match &mut self.scores {
            Scores::PlayerList(slot) => slot.add_score(session, reference, ids),
            Scores::BelowName(slot) => slot.add_score(session, reference, ids),
            // It selects its scores when it's rendered
            Scores::Sidebar(_) => {}
        }
    }

    pub fn player_registered(&mut self, context: &mut SlotContext, player: &PlayerListing) {
        if let Scores::PlayerList(slot) = &mut self.scores {
            slot.player_registered(context, player.username().unwrap_or_default(), player.geyser_id());
        }
    }

    pub fn player_entity_created(&mut self, context: &mut SlotContext, player: &Arc<PlayerEntity>) {
        if let Scores::BelowName(slot) = &mut self.scores {
            slot.player_registered(context, player);
        }
    }

    pub fn player_removed(&mut self, player: &PlayerListing) {
        match &mut self.scores {
            Scores::PlayerList(slot) => slot.player_removed(player),
            Scores::BelowName(slot) => slot.player_removed(player),
            Scores::Sidebar(_) => {}
        }
    }

    pub fn set_team_for(&mut self, team: &Arc<Team>, names: &HashSet<String>) {
        if let Scores::Sidebar(slot) = &mut self.scores {
            slot.set_team_for(team, names);
        }
    }
}
