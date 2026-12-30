//! What extensions of Geyser do, built in. All of it is off by default, see `docs/extras.md`
//!
//! No Java counterpart: the single files name the extensions they come from

pub mod actions;
pub mod menu;
pub mod player_list;

use crate::config::{Action, ActionsConfig, CosmeticsConfig, ExtrasConfig};

/// What a session keeps for them. Changes of the config are for who joins after them.
pub struct Extras {
    pub(crate) actions: ActionsConfig,
    pub(crate) menu: bool,
    pub(crate) cosmetics: CosmeticsConfig,
    pub(crate) player_list: Option<player_list::PlayerList>,
    inventory_press: actions::InventoryPress,
}

impl Extras {
    pub(crate) fn new(config: &ExtrasConfig) -> Self {
        let has_player_list = config.menu || config.actions.all().contains(&Action::PlayerList);
        Self {
            actions: config.actions,
            menu: config.menu,
            cosmetics: config.cosmetics.clone(),
            player_list: has_player_list.then(Default::default),
            inventory_press: Default::default(),
        }
    }
}

#[cfg(test)]
mod menu_tests;
#[cfg(test)]
pub(crate) mod testing {
    use std::sync::Arc;

    use super::*;
    use crate::session::GeyserSession;

    /// A player on a server with these extras
    pub(crate) async fn session_with(change: impl FnOnce(&mut ExtrasConfig)) -> Arc<GeyserSession> {
        let mut config = ExtrasConfig::default();
        change(&mut config);
        let mut session = GeyserSession::for_test().await;
        session.set_extras(Extras::new(&config));
        let session = Arc::new(session);
        session.set_self_ref(&session);
        session.set_spawned(true);
        session
    }
}
