//! Ported from: org/geysermc/geyser/scoreboard/display/score/SidebarDisplayScore.java
//! Ported from: org/geysermc/geyser/scoreboard/display/score/DisplayScore.java

use std::sync::Arc;

use bedrock_protocol_rs::packet::ScoreInfo;
use geyserite_protocol_java::packets::clientbound::NumberFormat;

use crate::scoreboard::{Objective, ScoreReference, Team};
use crate::text::RESET;
use crate::translator::text::convert_message;
use crate::translator::text_budget::TextBudget;

/// A line of the sidebar
pub struct SidebarDisplayScore {
    id: i64,
    reference: Arc<ScoreReference>,
    team: Option<Arc<Team>>,
    /// Sorts lines with the same score, as Bedrock orders them by name
    order: Option<&'static str>,
    /// The states of the reference and the team that Bedrock shows. None if it has to update.
    last_update: Option<i64>,
    last_team_update: Option<i64>,
    /// What was sent last
    sent: Option<Sent>,
    only_score_value_changed: bool,
}

/// The rest of the packet is the same for all scores of the slot
struct Sent {
    score: i32,
    name: Box<str>,
}

impl SidebarDisplayScore {
    pub fn new(id: i64, reference: Arc<ScoreReference>, team: Option<Arc<Team>>) -> Self {
        Self {
            id,
            reference,
            team,
            order: None,
            last_update: None,
            last_team_update: None,
            sent: None,
            only_score_value_changed: false,
        }
    }

    pub fn should_update(&self) -> bool {
        self.last_update != Some(self.reference.last_update())
            || self.team.as_ref().is_some_and(|team| self.last_team_update != Some(team.last_update()))
    }

    pub fn update(&mut self, objective: &Objective, locale: &str) {
        self.last_update = Some(self.reference.last_update());

        let mut name = self.reference.display_name().unwrap_or_else(|| self.name().to_string());
        if let Some(team) = &self.team {
            self.last_team_update = Some(team.last_update());
            name = team.display_name(&name);
        }
        // Bedrock always shows the score too
        let number_format = self.reference.number_format();
        if let Some(NumberFormat::Fixed(text)) = number_format.as_ref().or(objective.number_format()) {
            name = format!("{name} {}", TextBudget::NAME.run(|| convert_message(text, locale)));
        }
        if let Some(order) = self.order {
            name = format!("{order}{RESET}{name}");
        }

        if let Some(sent) = &self.sent {
            self.only_score_value_changed = *sent.name == *name;
        }
        self.sent = Some(Sent { score: self.score(), name: name.into() });
    }

    pub fn name(&self) -> &str {
        self.reference.name()
    }

    pub fn score(&self) -> i32 {
        self.reference.score()
    }

    pub fn set_order(&mut self, order: Option<&'static str>) {
        if self.order != order {
            self.order = order;
            self.last_update = None;
        }
    }

    pub fn team(&self) -> Option<&Arc<Team>> {
        self.team.as_ref()
    }

    pub fn set_team(&mut self, team: Option<Arc<Team>>) {
        if self.team.as_ref().map(Arc::as_ptr) != team.as_ref().map(Arc::as_ptr) {
            self.team = team;
            self.last_update = None;
        }
    }

    pub fn is_sent(&self) -> bool {
        self.sent.is_some()
    }

    /// What adds the score as it was sent last
    pub fn addition(&self, objective_id: &str) -> Option<ScoreInfo> {
        let Sent { score, name } = self.sent.as_ref()?;
        Some(ScoreInfo::for_fake(self.id, objective_id.to_string(), *score, name.to_string()))
    }

    /// What removes the score, if it was sent
    pub fn removal(&self, objective_id: &str) -> Option<ScoreInfo> {
        self.is_sent().then(|| ScoreInfo::for_removal(self.id, objective_id.to_string(), 0))
    }

    pub fn only_score_value_changed(&self) -> bool {
        self.only_score_value_changed
    }
}
