//! What a client shows besides the world. Nothing of it goes away by itself when a proxy brings the
//! player to another server, so it has to be taken away.

use std::collections::{BTreeMap, BTreeSet};

use bedrock_protocol_rs::packet::*;
use bedrock_protocol_rs::types::LevelEvent;
use bedrock_protocol_rs::BedrockPacket;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Screen {
    /// The titles, by the entity that is the boss
    pub boss_bars: BTreeMap<i64, String>,
    /// The names of the objectives, by the slot that shows them
    pub objectives: BTreeMap<String, String>,
    /// The objective of each line, what it says, and its score
    pub scores: BTreeMap<i64, (String, String, i32)>,
    pub title: String,
    pub subtitle: String,
    pub action_bar: String,
    /// The levels, by the id of the effect
    pub effects: BTreeMap<i32, i32>,
    pub commands: BTreeSet<String>,
    pub rains: bool,
    pub thunders: bool,
    pub time: i32,
    pub fog: Vec<String>,
    /// The entity the player sits on
    pub vehicle: Option<i64>,
    pub open_forms: BTreeSet<u32>,
    pub view_distance: i32,
}

impl Screen {
    pub(super) fn apply(&mut self, packet: &dyn BedrockPacket, runtime_id: u64, unique_id: i64) {
        let any = packet.as_any();
        if let Some(p) = any.downcast_ref::<BossEventPacket>() {
            match p.action {
                BossEventAction::Create | BossEventAction::UpdateName => {
                    self.boss_bars.insert(p.boss_unique_entity_id, p.title.clone());
                }
                BossEventAction::Remove => {
                    self.boss_bars.remove(&p.boss_unique_entity_id);
                }
                _ => {}
            }
        } else if let Some(p) = any.downcast_ref::<SetDisplayObjectivePacket>() {
            // Without an objective the slot gets empty
            if p.objective_id.is_empty() {
                self.objectives.remove(&p.display_slot);
            } else {
                self.objectives.insert(p.display_slot.clone(), p.objective_id.clone());
            }
        } else if let Some(p) = any.downcast_ref::<RemoveObjectivePacket>() {
            self.objectives.retain(|_, objective| *objective != p.objective_id);
            self.scores.retain(|_, (objective, ..)| *objective != p.objective_id);
        } else if let Some(p) = any.downcast_ref::<SetScorePacket>() {
            for info in &p.infos {
                match p.action {
                    ScoreAction::Set => self.scores.insert(info.scoreboard_id, (info.objective_id.clone(), info.name.clone(), info.score)),
                    ScoreAction::Remove => self.scores.remove(&info.scoreboard_id),
                };
            }
        } else if let Some(p) = any.downcast_ref::<SetTitlePacket>() {
            match p.title_type {
                TitleType::Clear | TitleType::Reset => {
                    self.title.clear();
                    self.subtitle.clear();
                    self.action_bar.clear();
                }
                TitleType::Title | TitleType::TitleJson => self.title.clone_from(&p.text),
                TitleType::Subtitle | TitleType::SubtitleJson => self.subtitle.clone_from(&p.text),
                TitleType::Actionbar | TitleType::ActionbarJson => self.action_bar.clone_from(&p.text),
                TitleType::Times => {}
            }
        } else if let Some(p) = any.downcast_ref::<MobEffectPacket>() {
            if p.runtime_entity_id == runtime_id {
                match p.event {
                    MobEffectEvent::Add | MobEffectEvent::Modify => self.effects.insert(p.effect_id, p.amplifier),
                    MobEffectEvent::Remove => self.effects.remove(&p.effect_id),
                    MobEffectEvent::None => None,
                };
            }
        } else if let Some(p) = any.downcast_ref::<AvailableCommandsPacket>() {
            self.commands = p.commands.iter().map(|command| command.name.clone()).collect();
        } else if let Some(p) = any.downcast_ref::<LevelEventPacket>() {
            match LevelEvent::from_id(p.event_type) {
                Some(LevelEvent::StartRaining) => self.rains = true,
                Some(LevelEvent::StopRaining) => self.rains = false,
                Some(LevelEvent::StartThunderstorm) => self.thunders = true,
                Some(LevelEvent::StopThunderstorm) => self.thunders = false,
                _ => {}
            }
        } else if let Some(p) = any.downcast_ref::<SetTimePacket>() {
            self.time = p.time;
        } else if let Some(p) = any.downcast_ref::<PlayerFogPacket>() {
            self.fog.clone_from(&p.fog_stack);
        } else if let Some(p) = any.downcast_ref::<SetEntityLinkPacket>() {
            if p.entity_link.to == unique_id {
                self.vehicle = (p.entity_link.link_type != EntityLinkType::Remove).then_some(p.entity_link.from);
            }
        } else if let Some(p) = any.downcast_ref::<ModalFormRequestPacket>() {
            self.open_forms.insert(p.form_id);
        } else if any.is::<ClientboundCloseFormPacket>() {
            self.open_forms.clear();
        } else if let Some(p) = any.downcast_ref::<ChunkRadiusUpdatedPacket>() {
            self.view_distance = p.radius;
        }
    }
}
