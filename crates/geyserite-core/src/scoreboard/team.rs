//! Ported from: org/geysermc/geyser/scoreboard/Team.java

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use geyserite_protocol_java::packets::clientbound::{NameTagVisibility, TeamColor};
use parking_lot::RwLock;

use super::{Scoreboard, LAST_UPDATE_DEFAULT, LAST_UPDATE_REMOVE};
use crate::entity::{send_dirty_entity_data, Entity, OwnedNametagContext};
use crate::session::GeyserSession;
use crate::text::{chat_color_for, RESET};
use crate::translator::text::convert_message_raw;
use crate::translator::text_budget::TextBudget;

/// All changes are made through the [`Scoreboard`], which is locked for them.
pub struct Team {
    state: RwLock<State>,
}

struct State {
    entities: Names,
    /// The ones of those that are spawned
    managed_entities: Vec<Arc<dyn Entity>>,
    name_tag_visibility: NameTagVisibility,
    color: Option<TeamColor>,
    prefix: Box<str>,
    suffix: Box<str>,
    last_update: i64,
}

/// Usernames of players, and uuids of other entities. The texts belong to `Scoreboard::player_to_team` as
/// well.
enum Names {
    /// This way a team with one player, of which there can be one for everybody, needs next to nothing
    Few(Vec<Arc<str>>),
    Many(Box<HashSet<Arc<str>>>),
}

/// With more names than this it is a set, as a server can have any number of them
const FEW_NAMES: usize = 32;

impl Default for Names {
    fn default() -> Self {
        Self::Few(Vec::new())
    }
}

impl Names {
    fn contains(&self, name: &str) -> bool {
        match self {
            Self::Few(names) => names.iter().any(|other| **other == *name),
            Self::Many(names) => names.contains(name),
        }
    }

    /// Returns the name if it is new
    fn insert(&mut self, name: &str) -> Option<Arc<str>> {
        if self.contains(name) {
            return None;
        }
        let name = Arc::<str>::from(name);
        match self {
            Self::Few(names) if names.len() < FEW_NAMES => {
                if names.is_empty() {
                    names.reserve_exact(1);
                }
                names.push(name.clone());
            }
            Self::Few(names) => {
                *self = Self::Many(Box::new(std::mem::take(names).into_iter().chain([name.clone()]).collect()));
            }
            Self::Many(names) => _ = names.insert(name.clone()),
        }
        Some(name)
    }

    /// Returns whether it was there
    fn remove(&mut self, name: &str) -> bool {
        match self {
            Self::Few(names) => {
                let position = names.iter().position(|other| **other == *name);
                position.map(|position| names.swap_remove(position)).is_some()
            }
            Self::Many(names) => names.remove(name),
        }
    }

    fn for_each(&self, action: impl FnMut(&Arc<str>)) {
        match self {
            Self::Few(names) => names.iter().for_each(action),
            Self::Many(names) => names.iter().for_each(action),
        }
    }
}

/// What a team shows around the names of its entities, which all have it
fn convert_affixes(session: &GeyserSession, prefix: &str, suffix: &str) -> (Box<str>, Box<str>) {
    let locale = session.locale();
    let convert = |text| convert_message_raw(text, &locale).into_boxed_str();
    TextBudget::NAME.run(|| (convert(prefix), convert(suffix)))
}

impl Team {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn register(
        scoreboard: &mut Scoreboard,
        session: &GeyserSession,
        players: &[String],
        prefix: &str,
        suffix: &str,
        visibility: Option<NameTagVisibility>,
        color: Option<TeamColor>,
    ) -> Arc<Self> {
        let (prefix, suffix) = convert_affixes(session, prefix, suffix);
        let team = Arc::new(Self {
            state: RwLock::new(State {
                entities: Names::default(),
                managed_entities: Vec::new(),
                name_tag_visibility: visibility.unwrap_or(NameTagVisibility::Always),
                color,
                prefix,
                suffix,
                last_update: LAST_UPDATE_DEFAULT,
            }),
        });
        team.add_entities(scoreboard, session, players);
        team
    }

    pub fn add_entities(self: &Arc<Self>, scoreboard: &mut Scoreboard, session: &GeyserSession, names: &[String]) {
        let mut added = HashSet::new();
        let mut old_teams = HashMap::new();
        for name in names {
            let Some(shared) = self.state.write().entities.insert(name) else { continue };
            added.insert(name.clone());
            // Java moves a player that is already in another team
            if let Some(old) = scoreboard.player_to_team.insert(shared, self.clone()) {
                old.state.write().entities.remove(name);
                old_teams.insert(Arc::as_ptr(&old), old);
            }
        }
        // Java goes through the entities for each name, which takes long if there are many of both
        for old in old_teams.values() {
            old.state.write().managed_entities.retain(|entity| !is_one_of(entity.as_ref(), &added));
        }
        if added.is_empty() {
            return;
        }
        scoreboard.set_team_for(self, &added);

        let entities = session.entity_cache().read().all_entities();
        let entities: Vec<_> = entities.into_iter().filter(|entity| is_one_of(entity.as_ref(), &added)).collect();
        self.state.write().managed_entities.extend(entities.iter().cloned());
        if added.contains(&session.username()) {
            refresh_all_entities(scoreboard, session);
        } else {
            update_nametags(scoreboard, session, &entities, Some(self));
        }
    }

    pub fn remove_entities(self: &Arc<Self>, scoreboard: &mut Scoreboard, session: &GeyserSession, names: &[String]) {
        let mut removed = HashSet::new();
        for name in names {
            if self.state.write().entities.remove(name) {
                removed.insert(name.clone());
            }
            if scoreboard.team_for(name).is_some_and(|team| Arc::ptr_eq(team, self)) {
                scoreboard.player_to_team.remove(name.as_str());
            }
        }

        let entities: Vec<_> = {
            let mut state = self.state.write();
            let managed = std::mem::take(&mut state.managed_entities);
            let (entities, managed) =
                managed.into_iter().partition(|entity| is_one_of(entity.as_ref(), &removed));
            state.managed_entities = managed;
            entities
        };
        if removed.contains(&session.username()) {
            refresh_all_entities(scoreboard, session);
        } else {
            update_nametags(scoreboard, session, &entities, None);
        }
    }

    pub fn has_entity(&self, name: &str) -> bool {
        self.state.read().entities.contains(name)
    }

    /// A name the way that this team shows it
    pub fn display_name(&self, name: &str) -> String {
        let state = self.state.read();
        let color = state.color.map_or("", chat_color_for);
        let (prefix, suffix) = (&state.prefix, &state.suffix);
        // Unlike on Java, a color doesn't reset the formatting
        format!("{color}{prefix}{RESET}{color}{name}{RESET}{color}{suffix}")
    }

    /// Whether someone sees the name tags of this team
    pub fn is_visible_for(&self, viewer: &str, scoreboard: &Scoreboard) -> bool {
        let visibility = self.state.read().name_tag_visibility;
        match visibility {
            NameTagVisibility::Always => true,
            NameTagVisibility::Never => false,
            NameTagVisibility::HideForOwnTeam => !self.has_entity(viewer),
            // Someone without a team sees them too
            NameTagVisibility::HideForOtherTeams => {
                scoreboard.team_for(viewer).is_none_or(|team| std::ptr::eq(team.as_ref(), self))
            }
        }
    }

    pub fn update_properties(
        &self,
        scoreboard: &mut Scoreboard,
        session: &GeyserSession,
        prefix: &str,
        suffix: &str,
        visibility: Option<NameTagVisibility>,
        color: Option<TeamColor>,
    ) {
        let (prefix, suffix) = convert_affixes(session, prefix, suffix);
        let viewer = session.username();
        let was_visible = self.is_visible_for(&viewer, scoreboard);

        let mut state = self.state.write();
        let changed = state.prefix != prefix || state.suffix != suffix || state.color != color;
        state.prefix = prefix;
        state.suffix = suffix;
        state.color = color;
        if let Some(visibility) = visibility {
            state.name_tag_visibility = visibility;
        }
        if changed {
            state.last_update = scoreboard.ids.next_update();
        }
        let entities = state.managed_entities.clone();
        drop(state);

        // The scores don't care about the visibility
        if changed || self.is_visible_for(&viewer, scoreboard) != was_visible {
            update_nametags(scoreboard, session, &entities, Some(self));
        }
    }

    pub(super) fn remove(&self, scoreboard: &mut Scoreboard, session: &GeyserSession) {
        let (names, entities) = {
            let mut state = self.state.write();
            state.last_update = LAST_UPDATE_REMOVE;
            // Nobody asks a removed team for its names
            (std::mem::take(&mut state.entities), state.managed_entities.clone())
        };
        names.for_each(|name| _ = scoreboard.player_to_team.remove(name));
        if names.contains(&session.username()) {
            refresh_all_entities(scoreboard, session);
        } else {
            update_nametags(scoreboard, session, &entities, None);
        }
    }

    pub(super) fn on_entity_spawn(&self, scoreboard: &Scoreboard, session: &GeyserSession, entity: &Arc<dyn Entity>) {
        self.state.write().managed_entities.push(entity.clone());
        update_nametags(scoreboard, session, std::slice::from_ref(entity), Some(self));
    }

    pub(super) fn on_entity_remove(&self, entity: &Arc<dyn Entity>) {
        self.state.write().managed_entities.retain(|managed| !Arc::ptr_eq(managed, entity));
    }

    pub fn color(&self) -> Option<TeamColor> {
        self.state.read().color
    }

    pub fn last_update(&self) -> i64 {
        self.state.read().last_update
    }

    pub fn is_removed(&self) -> bool {
        self.last_update() == LAST_UPDATE_REMOVE
    }
}

fn is_one_of(entity: &dyn Entity, names: &HashSet<String>) -> bool {
    entity.team_identifier().is_some_and(|name| names.contains(&name))
}

fn update_nametags(
    scoreboard: &Scoreboard,
    session: &GeyserSession,
    entities: &[Arc<dyn Entity>],
    team: Option<&Team>,
) {
    let context = OwnedNametagContext::for_session(session);
    for entity in entities {
        entity.update_nametag(team, &context.as_context(scoreboard));
        send_dirty_entity_data(session, entity.as_ref());
    }
}

/// Our own team decides which names of other teams we see, so a change of it affects everyone.
fn refresh_all_entities(scoreboard: &Scoreboard, session: &GeyserSession) {
    let entities = session.entity_cache().read().all_entities();
    let context = OwnedNametagContext::for_session(session);
    for entity in entities {
        let name = entity.team_identifier();
        let team = name.and_then(|name| scoreboard.team_for(&name));
        entity.update_nametag(team.map(Arc::as_ref), &context.as_context(scoreboard));
        send_dirty_entity_data(session, entity.as_ref());
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    #[test]
    fn names_are_the_same_as_in_a_set() {
        let (mut names, mut expected) = (Names::default(), HashSet::new());
        // Always the same, but not regular
        let random = |index: u32| index.wrapping_mul(0x9E37_79B9) >> 16;
        for index in 0..5000 {
            let name = (random(index) % 100).to_string();
            if random(index + 5000) % 3 == 0 {
                assert_eq!(names.remove(&name), expected.remove(&name));
            } else {
                assert_eq!(names.insert(&name).is_some(), expected.insert(name.clone()));
            }
            assert_eq!(names.contains(&name), expected.contains(&name));
        }
        let mut all = HashSet::new();
        names.for_each(|name| assert!(all.insert(name.to_string())));
        assert_eq!(all, expected);
    }

    #[tokio::test]
    async fn large_teams_do_not_hold_up_the_session() {
        let session = GeyserSession::for_test().await;
        // The order that was the slowest for a sorted list
        let names: Vec<_> = (0..100_000).rev().map(|index| format!("{index:06}")).collect();
        let started = Instant::now();
        let mut scoreboard = session.scoreboard();
        assert!(scoreboard.register_new_team(&session, "team", &names, "\"\"", "\"\"", None, None));
        let team = scoreboard.team("team").unwrap();
        assert!(names.iter().all(|name| team.has_entity(name)));
        team.remove_entities(&mut scoreboard, &session, &names[..50_000]);
        assert!(scoreboard.team_for(&names[0]).is_none() && scoreboard.team_for(&names[99_999]).is_some());
        scoreboard.remove_team(&session, "team");
        assert!(scoreboard.team_for(&names[99_999]).is_none());
        assert!(started.elapsed() < Duration::from_secs(3), "{:?}", started.elapsed());
    }
}
