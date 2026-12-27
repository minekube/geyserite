//! Everything the Java server told us about objectives and teams, and what Bedrock shows of it.
//!
//! An objective is inactive until it's displayed in a slot. Its scores can change before that,
//! but Bedrock only hears of the scores that a slot shows: the lines that fit in the sidebar, and
//! the players that are online for the player list and below the names.
//!
//! Ported from: org/geysermc/geyser/scoreboard/Scoreboard.java

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use bedrock_protocol_rs::packet::{RemoveObjectivePacket, ScoreInfo, SetScorePacket};
use geyserite_protocol_java::packets::clientbound::{
    NameTagVisibility, NumberFormat, ScoreType, ScoreboardPosition, TeamColor,
};

use super::display::slot::{DisplaySlot, SlotContext, SlotHandle};
use super::{Name, Objective, Team};
use crate::entity::{Entity, PlayerEntity, PlayerListing};
use crate::geyser::Geyser;
use crate::session::GeyserSession;

/// The Bedrock enum with the names of all teams, for command suggestions.
pub const TEAMS_ENUM: &str = "Geyser_Teams";

#[derive(Default)]
pub struct Ids {
    next_display: i64,
    next_update: i64,
}

impl Ids {
    /// The id of a slot or of a score in it
    pub fn next_display(&mut self) -> i64 {
        self.next_display += 1;
        self.next_display - 1
    }

    pub fn next_update(&mut self) -> i64 {
        self.next_update += 1;
        self.next_update - 1
    }
}

#[derive(Default)]
pub struct Scoreboard {
    pub(super) ids: Ids,
    objectives: HashMap<String, Objective>,
    objective_slots: BTreeMap<ScoreboardPosition, DisplaySlot>,
    /// Slots that Bedrock still displays, but that have to go with the next update
    removed_slots: Vec<SlotHandle>,
    teams: BTreeMap<Name, Arc<Team>>,
    /// A name is in one team at a time, whatever the teams themselves were told last
    pub(super) player_to_team: HashMap<Name, Arc<Team>>,
    last_sidebar_color: Option<TeamColor>,
    last_sidebar_id: Option<String>,
}

impl Scoreboard {
    /// Clears everything that is displayed and forgets all objectives and teams.
    pub fn reset(&mut self, session: &GeyserSession) {
        for slot in std::mem::take(self).objective_slots.into_values() {
            slot.handle().remove(session);
        }
    }

    /// Returns whether the objective is new. Java ignores objectives that already exist.
    pub fn register_new_objective(&mut self, name: &str) -> bool {
        if self.objectives.contains_key(name) {
            return false;
        }
        self.objectives.insert(name.to_string(), Objective::default());
        true
    }

    pub fn objective(&self, name: &str) -> Option<&Objective> {
        self.objectives.get(name)
    }

    pub fn update_objective(
        &mut self,
        session: &GeyserSession,
        name: &str,
        display_name: &str,
        score_type: ScoreType,
        number_format: Option<NumberFormat>,
    ) {
        let Some(objective) = self.objectives.get_mut(name) else { return };
        if !objective.update_properties(display_name, score_type, number_format, &session.locale(), &mut self.ids) {
            return;
        }
        for handle in objective.active_slots() {
            if let Some(slot) = displayed(&mut self.objective_slots, handle) {
                slot.mark_needs_update();
            }
        }
    }

    /// Returns whether Bedrock displays the objective, so it has to be told.
    pub fn remove_objective(&mut self, name: &str) -> bool {
        let Some(objective) = self.objectives.remove(name) else { return false };
        for handle in objective.active_slots() {
            if displayed(&mut self.objective_slots, handle).is_some() {
                self.objective_slots.remove(&handle.position());
            }
            self.removed_slots.push(handle.clone());
        }
        objective.has_display_slot()
    }

    /// Displays an objective in a slot. Without a name the slot is cleared.
    pub fn display_objective(&mut self, session: &GeyserSession, name: &str, position: ScoreboardPosition) {
        if !name.is_empty() && !self.objectives.contains_key(name) {
            return;
        }
        // Java keeps the old slot in its objective, so the objective has more of them each time. If it
        // is displayed again in the same slot, the client isn't told that the old one is gone.
        if let Some(slot) = self.objective_slots.remove(&position) {
            if let Some(objective) = self.objectives.get_mut(slot.objective()) {
                objective.remove_display_slot(slot.handle());
            }
            self.removed_slots.push(slot.handle().clone());
        }
        let Some(objective) = self.objectives.get_mut(name) else { return };
        let handle = SlotHandle::new(self.ids.next_display(), position);
        objective.add_display_slot(handle.clone());
        let mut context = SlotContext {
            session,
            objective,
            ids: &mut self.ids,
            player_to_team: &self.player_to_team,
        };
        let slot = DisplaySlot::new(handle, name, &mut context);
        self.objective_slots.insert(position, slot);
    }

    pub fn set_score(
        &mut self,
        session: &GeyserSession,
        objective: &str,
        owner: &str,
        score: i32,
        display_name: Option<&str>,
        number_format: Option<NumberFormat>,
    ) {
        let Some(objective) = self.objectives.get_mut(objective) else { return };
        let locale = session.locale();
        let added = objective.set_score(owner, score, display_name, number_format, &locale, &mut self.ids);
        let Some(reference) = added else { return };
        for handle in objective.active_slots() {
            if let Some(slot) = displayed(&mut self.objective_slots, handle) {
                slot.add_score(session, &reference, &mut self.ids);
            }
        }
    }

    pub fn remove_score(&mut self, objective: &str, owner: &str) {
        if let Some(objective) = self.objectives.get_mut(objective) {
            objective.remove_score(owner);
        }
    }

    pub fn reset_player_scores(&mut self, owner: &str) {
        for objective in self.objectives.values_mut() {
            objective.remove_score(owner);
        }
    }

    /// Returns whether the team is new. Java ignores teams that already exist.
    pub fn register_new_team(
        &mut self,
        session: &GeyserSession,
        name: &str,
        players: &[String],
        prefix: &str,
        suffix: &str,
        visibility: Option<NameTagVisibility>,
        color: Option<TeamColor>,
    ) -> bool {
        if self.teams.contains_key(name) {
            if *super::SHOW_SCOREBOARD_LOGS {
                tracing::info!(
                    "Ignoring a team for {}. It overrides without removing old team. (team_len={})",
                    crate::privacy::runtime_detail(&session.username()),
                    name.len()
                );
            }
            return false;
        }
        let team = Team::register(self, session, players, prefix, suffix, visibility, color);
        self.teams.insert(name.into(), team);

        // The client accepts this even if it doesn't know the enum
        if Geyser::try_instance().is_none_or(|geyser| geyser.config().advanced.add_team_suggestions) {
            session.add_command_enum(TEAMS_ENUM, name);
        }
        true
    }

    pub fn team(&self, name: &str) -> Option<Arc<Team>> {
        self.teams.get(name).cloned()
    }

    /// The team of a player by username, or of any other entity by its uuid
    pub fn team_for(&self, name: &str) -> Option<&Arc<Team>> {
        self.player_to_team.get(name)
    }

    fn team_of(&self, entity: &dyn Entity) -> Option<Arc<Team>> {
        // Most servers have no teams, and the identifier of a mob is a text that has to be made
        if self.player_to_team.is_empty() {
            return None;
        }
        self.team_for(&entity.team_identifier()?).cloned()
    }

    pub fn remove_team(&mut self, session: &GeyserSession, name: &str) {
        if let Some(team) = self.teams.remove(name) {
            team.remove(self, session);
            session.remove_command_enum(TEAMS_ENUM, name);
        }
    }

    pub fn team_names(&self) -> Vec<String> {
        self.teams.keys().map(|name| name.to_string()).collect()
    }

    /// Tells the sidebars that these names moved to another team.
    pub(super) fn set_team_for(&mut self, team: &Arc<Team>, names: &HashSet<String>) {
        for slot in self.objective_slots.values_mut() {
            slot.set_team_for(team, names);
        }
    }

    /// Sends everything that changed since the last update.
    pub fn on_update(&mut self, session: &GeyserSession) {
        let sidebar = self.select_sidebar(session);

        // The client can crash if a slot gets a new objective before the old one is removed
        for slot in std::mem::take(&mut self.removed_slots) {
            slot.remove(session);
        }

        let mut added = Vec::new();
        let mut removed = Vec::new();
        self.render(session, ScoreboardPosition::PlayerList, &mut added, &mut removed);
        self.render(session, sidebar, &mut added, &mut removed);
        self.render(session, ScoreboardPosition::BelowName, &mut added, &mut removed);

        if !removed.is_empty() {
            session.send_packet(&SetScorePacket::remove(removed));
        }
        if !added.is_empty() {
            session.send_packet(&SetScorePacket::set(added));
        }
    }

    /// Finds the sidebar to display, which can be one that is only for the color of our team.
    fn select_sidebar(&mut self, session: &GeyserSession) -> ScoreboardPosition {
        let team_color = self.team_for(&session.username()).and_then(|team| team.color());
        let position = team_color
            .and_then(|color| self.objective_slots.keys().find(|slot| sidebar_color(**slot) == Some(color)))
            .copied()
            .unwrap_or(ScoreboardPosition::Sidebar);

        let slot = self.objective_slots.get_mut(&position);
        let color = slot.as_ref().and_then(|slot| sidebar_color(slot.handle().position()));
        let id = slot.as_ref().map(|slot| slot.handle().objective_id().to_string());
        if self.last_sidebar_color != color {
            if let Some(last_id) = self.last_sidebar_id.take().filter(|last_id| Some(last_id) != id.as_ref()) {
                session.send_packet(&RemoveObjectivePacket::new(&last_id));
            }
            if let Some(slot) = slot {
                slot.mark_needs_add();
            }
        }
        self.last_sidebar_color = color;
        self.last_sidebar_id = id;
        position
    }

    fn render(
        &mut self,
        session: &GeyserSession,
        position: ScoreboardPosition,
        added: &mut Vec<ScoreInfo>,
        removed: &mut Vec<ScoreInfo>,
    ) {
        let Some(slot) = self.objective_slots.get_mut(&position) else { return };
        let Some(objective) = self.objectives.get(slot.objective()) else { return };
        let mut context = SlotContext {
            session,
            objective,
            ids: &mut self.ids,
            player_to_team: &self.player_to_team,
        };
        slot.render(&mut context, added, removed);
    }

    /// A player was added to the player list. They don't have to be spawned.
    pub fn player_registered(&mut self, session: &GeyserSession, player: &PlayerListing) {
        self.for_slots(session, |slot, context| slot.player_registered(context, player));
    }

    /// A player of the player list is about to be spawned for the first time. Only now there is a
    /// name for a text to be below of.
    pub fn player_entity_created(&mut self, session: &GeyserSession, player: &Arc<PlayerEntity>) {
        self.for_slots(session, |slot, context| slot.player_entity_created(context, player));
    }

    fn for_slots(&mut self, session: &GeyserSession, action: impl Fn(&mut DisplaySlot, &mut SlotContext)) {
        for slot in self.objective_slots.values_mut() {
            let Some(objective) = self.objectives.get(slot.objective()) else { continue };
            let mut context = SlotContext {
                session,
                objective,
                ids: &mut self.ids,
                player_to_team: &self.player_to_team,
            };
            action(slot, &mut context);
        }
    }

    pub fn player_removed(&mut self, player: &PlayerListing) {
        for slot in self.objective_slots.values_mut() {
            slot.player_removed(player);
        }
    }

    /// An entity is about to be spawned. Its team styles its name before Bedrock sees it.
    pub fn entity_registered(&mut self, session: &GeyserSession, entity: &Arc<dyn Entity>) {
        if let Some(team) = self.team_of(entity.as_ref()) {
            team.on_entity_spawn(self, session, entity);
        }
    }

    pub fn entity_removed(&mut self, entity: &Arc<dyn Entity>) {
        if let Some(team) = self.team_of(entity.as_ref()) {
            team.on_entity_remove(entity);
        }
    }
}

/// The slot, unless something else was displayed at its position since then
fn displayed<'a>(
    slots: &'a mut BTreeMap<ScoreboardPosition, DisplaySlot>,
    handle: &SlotHandle,
) -> Option<&'a mut DisplaySlot> {
    slots.get_mut(&handle.position()).filter(|slot| slot.handle() == handle)
}

/// The team color that a sidebar is for
fn sidebar_color(position: ScoreboardPosition) -> Option<TeamColor> {
    match position {
        ScoreboardPosition::PlayerList | ScoreboardPosition::Sidebar | ScoreboardPosition::BelowName => None,
        ScoreboardPosition::SidebarTeamBlack => Some(TeamColor::Black),
        ScoreboardPosition::SidebarTeamDarkBlue => Some(TeamColor::DarkBlue),
        ScoreboardPosition::SidebarTeamDarkGreen => Some(TeamColor::DarkGreen),
        ScoreboardPosition::SidebarTeamDarkAqua => Some(TeamColor::DarkAqua),
        ScoreboardPosition::SidebarTeamDarkRed => Some(TeamColor::DarkRed),
        ScoreboardPosition::SidebarTeamDarkPurple => Some(TeamColor::DarkPurple),
        ScoreboardPosition::SidebarTeamGold => Some(TeamColor::Gold),
        ScoreboardPosition::SidebarTeamGray => Some(TeamColor::Gray),
        ScoreboardPosition::SidebarTeamDarkGray => Some(TeamColor::DarkGray),
        ScoreboardPosition::SidebarTeamBlue => Some(TeamColor::Blue),
        ScoreboardPosition::SidebarTeamGreen => Some(TeamColor::Green),
        ScoreboardPosition::SidebarTeamAqua => Some(TeamColor::Aqua),
        ScoreboardPosition::SidebarTeamRed => Some(TeamColor::Red),
        ScoreboardPosition::SidebarTeamLightPurple => Some(TeamColor::LightPurple),
        ScoreboardPosition::SidebarTeamYellow => Some(TeamColor::Yellow),
        ScoreboardPosition::SidebarTeamWhite => Some(TeamColor::White),
    }
}
