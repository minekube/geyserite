//! Ported from: org/geysermc/geyser/scoreboard/Team.java

use std::collections::HashSet;
use std::sync::Arc;

use geyserite_protocol_java::packets::clientbound::{NameTagVisibility, TeamColor};
use parking_lot::RwLock;

use super::{Scoreboard, LAST_UPDATE_DEFAULT, LAST_UPDATE_REMOVE};
use crate::entity::{send_dirty_entity_data, Entity, OwnedNametagContext};
use crate::session::GeyserSession;
use crate::text::{chat_color_for, RESET};
use crate::translator::text::convert_message_raw;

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

/// Usernames of players, and uuids of other entities. In order, so that a name is found fast in a large
/// team, and a team with one player, of which there can be one for everybody, needs next to nothing. The
/// texts belong to `Scoreboard::player_to_team` as well.
#[derive(Default)]
struct Names(Vec<Arc<str>>);

impl Names {
    fn position(&self, name: &str) -> Result<usize, usize> {
        self.0.binary_search_by(|other| (**other).cmp(name))
    }

    fn contains(&self, name: &str) -> bool {
        self.position(name).is_ok()
    }

    /// Returns the name if it is new
    fn insert(&mut self, name: &str) -> Option<Arc<str>> {
        let position = self.position(name).err()?;
        if self.0.is_empty() {
            self.0.reserve_exact(1);
        }
        let name = Arc::<str>::from(name);
        self.0.insert(position, name.clone());
        Some(name)
    }

    /// Returns whether it was there
    fn remove(&mut self, name: &str) -> bool {
        self.position(name).map(|position| self.0.remove(position)).is_ok()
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
                managed_entities: Vec::new(),
                name_tag_visibility: visibility.unwrap_or(NameTagVisibility::Always),
                color,
                prefix: convert_message_raw(prefix, &locale).into(),
                suffix: convert_message_raw(suffix, &locale).into(),
                last_update: LAST_UPDATE_DEFAULT,
            }),
        });
        team.add_entities(scoreboard, session, players);
        team
    }

    pub fn add_entities(self: &Arc<Self>, scoreboard: &mut Scoreboard, session: &GeyserSession, names: &[String]) {
        let mut added = HashSet::new();
        for name in names {
            let Some(shared) = self.state.write().entities.insert(name) else { continue };
            added.insert(name.clone());
            // Java moves a player that is already in another team
            if let Some(old) = scoreboard.player_to_team.insert(shared, self.clone()) {
                let mut old = old.state.write();
                old.entities.remove(name);
                old.managed_entities.retain(|entity| entity.team_identifier().as_ref() != Some(name));
            }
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
        let (locale, viewer) = (session.locale(), session.username());
        let prefix = convert_message_raw(prefix, &locale).into_boxed_str();
        let suffix = convert_message_raw(suffix, &locale).into_boxed_str();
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
            (Names(state.entities.0.clone()), state.managed_entities.clone())
        };
        for name in &names.0 {
            scoreboard.player_to_team.remove(name);
        }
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
