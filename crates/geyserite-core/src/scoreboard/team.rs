//! Ported from: org/geysermc/geyser/scoreboard/Team.java

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock};

use geyserite_protocol_java::packets::clientbound::{NameTagVisibility, TeamColor};
use parking_lot::RwLock;

use super::{Name, Scoreboard, LAST_UPDATE_DEFAULT, LAST_UPDATE_REMOVE};
use crate::entity::{send_dirty_entity_data, Entity, OwnedNametagContext};
use crate::session::GeyserSession;
use crate::text::{chat_color_for, RESET};
use crate::translator::text::convert_message_raw;
use crate::translator::text_budget::TextBudget;
use crate::util::interner::{Interned, Interner};

/// All changes are made through the [`Scoreboard`], which is locked for them.
pub struct Team {
    state: RwLock<State>,
}

struct State {
    entities: Names,
    /// The ones of those that are spawned, which most teams have none of
    #[allow(clippy::box_collection)] // so that nothing takes 8 bytes instead of 24
    managed_entities: Option<Box<Vec<Arc<dyn Entity>>>>,
    name_tag_visibility: NameTagVisibility,
    color: Option<TeamColor>,
    affixes: Interned<Affixes>,
    last_update: i64,
}

impl State {
    fn managed(&self) -> impl Iterator<Item = &Arc<dyn Entity>> {
        self.managed_entities.iter().flat_map(|entities| entities.iter())
    }

    fn manage(&mut self, entities: impl IntoIterator<Item = Arc<dyn Entity>>) {
        let mut entities = entities.into_iter().peekable();
        if entities.peek().is_some() {
            self.managed_entities.get_or_insert_default().extend(entities);
        }
    }

    fn retain_managed(&mut self, keep: impl FnMut(&Arc<dyn Entity>) -> bool) {
        if let Some(entities) = &mut self.managed_entities {
            entities.retain(keep);
            if entities.is_empty() {
                self.managed_entities = None;
            }
        }
    }
}

/// What a team puts around the names of its entities, in the format of Bedrock. Many teams of a server have
/// the same, and everybody who is on it.
#[derive(PartialEq, Eq, Hash)]
struct Affixes {
    prefix: Box<str>,
    suffix: Box<str>,
}

static AFFIXES: LazyLock<Interner<Affixes>> = LazyLock::new(Interner::default);

impl Affixes {
    fn convert(prefix: &str, suffix: &str, locale: &str) -> Interned<Self> {
        let convert = |text| convert_message_raw(text, locale).into();
        let (prefix, suffix) = TextBudget::NAME.run(|| (convert(prefix), convert(suffix)));
        AFFIXES.intern(Self { prefix, suffix })
    }
}

/// Usernames of players, and uuids of other entities
#[allow(clippy::box_collection)] // so that a team with one name is small
enum Names {
    /// Plugins that sort the player list make a team for everybody
    One(Name),
    Few(Box<Vec<Name>>),
    Many(Box<HashSet<Name>>),
}

/// With more names than this it is a set, as a server can have any number of them
const FEW_NAMES: usize = 32;

impl Default for Names {
    fn default() -> Self {
        Self::Few(Box::default())
    }
}

impl Names {
    fn contains(&self, name: &str) -> bool {
        match self {
            Self::One(other) => **other == *name,
            Self::Few(names) => names.iter().any(|other| **other == *name),
            Self::Many(names) => names.contains(name),
        }
    }

    /// Returns the name if it is new
    fn insert(&mut self, name: &str) -> Option<Name> {
        if self.contains(name) {
            return None;
        }
        let name = Name::from(name);
        match self {
            Self::One(first) => *self = Self::Few(Box::new(vec![first.clone(), name.clone()])),
            Self::Few(names) if names.is_empty() => *self = Self::One(name.clone()),
            Self::Few(names) if names.len() < FEW_NAMES => names.push(name.clone()),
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
            Self::One(other) => {
                let was_there = **other == *name;
                if was_there {
                    *self = Self::default();
                }
                was_there
            }
            Self::Few(names) => {
                let position = names.iter().position(|other| **other == *name);
                position.map(|position| names.swap_remove(position)).is_some()
            }
            Self::Many(names) => names.remove(name),
        }
    }

    fn for_each(&self, mut action: impl FnMut(&Name)) {
        match self {
            Self::One(name) => action(name),
            Self::Few(names) => names.iter().for_each(action),
            Self::Many(names) => names.iter().for_each(action),
        }
    }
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
        let locale = session.locale();
        let team = Arc::new(Self {
            state: RwLock::new(State {
                entities: Names::default(),
                managed_entities: None,
                name_tag_visibility: visibility.unwrap_or(NameTagVisibility::Always),
                color,
                affixes: Affixes::convert(prefix, suffix, &locale),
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
            old.state.write().retain_managed(|entity| !is_one_of(entity.as_ref(), &added));
        }
        if added.is_empty() {
            return;
        }
        scoreboard.set_team_for(self, &added);

        let entities = session.entity_cache().read().all_entities();
        let entities: Vec<_> = entities.into_iter().filter(|entity| is_one_of(entity.as_ref(), &added)).collect();
        self.state.write().manage(entities.iter().cloned());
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
            let is_removed = |entity: &Arc<dyn Entity>| is_one_of(entity.as_ref(), &removed);
            let entities = state.managed().filter(|entity| is_removed(entity)).cloned().collect();
            state.retain_managed(|entity| !is_removed(entity));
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
        let Affixes { prefix, suffix } = &*state.affixes;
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
        let (locale, viewer) = (session.locale(), session.username());
        let affixes = Affixes::convert(prefix, suffix, &locale);
        let was_visible = self.is_visible_for(&viewer, scoreboard);

        let mut state = self.state.write();
        let changed = state.affixes != affixes || state.color != color;
        state.affixes = affixes;
        state.color = color;
        if let Some(visibility) = visibility {
            state.name_tag_visibility = visibility;
        }
        if changed {
            state.last_update = scoreboard.ids.next_update();
        }
        let entities: Vec<_> = state.managed().cloned().collect();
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
            (std::mem::take(&mut state.entities), state.managed().cloned().collect::<Vec<_>>())
        };
        names.for_each(|name| _ = scoreboard.player_to_team.remove(&**name));
        if names.contains(&session.username()) {
            refresh_all_entities(scoreboard, session);
        } else {
            update_nametags(scoreboard, session, &entities, None);
        }
    }

    pub(super) fn on_entity_spawn(&self, scoreboard: &Scoreboard, session: &GeyserSession, entity: &Arc<dyn Entity>) {
        self.state.write().manage([entity.clone()]);
        update_nametags(scoreboard, session, std::slice::from_ref(entity), Some(self));
    }

    pub(super) fn on_entity_remove(&self, entity: &Arc<dyn Entity>) {
        self.state.write().retain_managed(|managed| !Arc::ptr_eq(managed, entity));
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

    #[cfg(unix)]
    #[tokio::test]
    async fn large_teams_do_not_hold_up_the_session() {
        let session = GeyserSession::for_test().await;
        // The order that was the slowest for a sorted list
        let names: Vec<_> = (0..100_000).rev().map(|index| format!("{index:06}")).collect();
        let before = crate::test_time::thread_time();
        let mut scoreboard = session.scoreboard();
        assert!(scoreboard.register_new_team(&session, "team", &names, "\"\"", "\"\"", None, None));
        let team = scoreboard.team("team").unwrap();
        assert!(names.iter().all(|name| team.has_entity(name)));
        team.remove_entities(&mut scoreboard, &session, &names[..50_000]);
        assert!(scoreboard.team_for(&names[0]).is_none() && scoreboard.team_for(&names[99_999]).is_some());
        scoreboard.remove_team(&session, "team");
        assert!(scoreboard.team_for(&names[99_999]).is_none());
        let time = crate::test_time::thread_time() - before;
        assert!(time.as_secs() < 3, "{time:?}");
    }
}
