//! A menu with what players of Java Edition have on keys and in the pause menu
//!
//! Ported from: dev/letsgoaway/geyserextras/core/menus/MainMenu.java
//! Ported from: dev/letsgoaway/geyserextras/core/parity/java/menus/serverlinks/ServerLinksMenu.java
//! Link: https://github.com/leemwood/GeyserPlus/tree/master/core/src/main/java/dev/letsgoaway/geyserextras/core
//!
//! Its settings are the ones of Geyser, and links are shown like the ones in a dialog of the server.

use geyserite_api::TriState;

use super::actions;
use crate::command::GeyserCommand;
use crate::config::{Action, ExtrasConfig};
use crate::session::dialog::Dialog;
use crate::session::form::Form;
use crate::session::GeyserSession;
use crate::util::settings_utils;

#[derive(Clone, Copy)]
enum Entry {
    Action(Action),
    Settings,
    ServerLinks,
}

/// The entries with their texts and images. The client translates texts with a percent sign.
const ENTRIES: [(Entry, &str, &str); 7] = [
    (Entry::Action(Action::SwapOffhand), "key.swapOffhand", "textures/ui/move.png"),
    (Entry::Action(Action::Reconnect), "%profileScreen.reload", "textures/ui/refresh_hover.png"),
    (Entry::Settings, "%menu.settings", "textures/ui/settings_glyph_color_2x.png"),
    (Entry::Action(Action::Advancements), "gui.advancements", "textures/ui/achievements.png"),
    (Entry::Action(Action::Statistics), "gui.stats", "textures/ui/world_glyph_color_2x_black_outline.png"),
    (Entry::Action(Action::PlayerList), "key.playerlist", "textures/ui/Local.png"),
    (Entry::ServerLinks, "menu.server_links.title", "textures/ui/external_link.png"),
];

/// The commands that are only there with this config
pub(crate) fn commands(config: &ExtrasConfig) -> Option<GeyserCommand> {
    let open = |session: &GeyserSession| {
        // A reload can turn it off, but doesn't change which commands there are
        if session.extras().menu {
            open(session);
        }
    };
    config.menu.then(|| {
        GeyserCommand::new(
            "menu",
            "Opens a menu with what Java Edition has on keys",
            "geyser.command.menu",
            Some(TriState::True),
            move |context| {
                if let Some(session) = context.source.session() {
                    open(&session);
                }
            },
        )
        .bedrock_only()
    })
}

pub(super) fn open(session: &GeyserSession) {
    let is_there = |entry: &Entry| match entry {
        Entry::Action(Action::Reconnect) => actions::address_to_reconnect(session).is_some(),
        Entry::ServerLinks => !session.server_links().is_empty(),
        _ => true,
    };
    let entries: Vec<_> = ENTRIES.into_iter().filter(|(entry, ..)| is_there(entry)).collect();
    let form = Form::simple("menu.game").translated(settings_utils::translate_entry, &session.locale());
    let form = entries.iter().fold(form, |form, (_, text, image)| form.image_button(text, image));
    session.send_form(form.on_button(move |session, button| match button.map(|button| entries[button].0) {
        Some(Entry::Action(action)) => _ = actions::run(session, action),
        Some(Entry::Settings) => session.send_form(settings_utils::build_form(session)),
        Some(Entry::ServerLinks) => session.dialog_manager().open_dialog(session, Dialog::of_server_links()),
        None => {}
    }));
}
