//! The player list of Java Edition as a form, with the names, the texts and the pings that Bedrock doesn't show
//!
//! Ported from: dev/letsgoaway/geyserextras/core/parity/java/menus/tablist/PlayerListMenu.java
//! Ported from: dev/letsgoaway/geyserextras/core/parity/java/menus/tablist/TabListData.java
//! Ported from: dev/letsgoaway/geyserextras/core/injectors/java/JavaPlayerInfoUpdateInjector.java
//! Ported from: dev/letsgoaway/geyserextras/core/injectors/java/JavaTabListInjector.java
//! Link: https://github.com/leemwood/GeyserPlus/tree/master/core/src/main/java/dev/letsgoaway/geyserextras/core
//!
//! There the client loads the heads of all players from another website, here the list has no pictures.

use std::collections::HashMap;
use std::sync::Arc;

use bedrock_protocol_rs::packet::ShowProfilePacket;
use geyserite_protocol_java::packets::clientbound::{ClientboundPlayerInfoUpdatePacket, PlayerListEntry};
use geyserite_protocol_java::packets::serverbound::GameMode;
use geyserite_protocol_java::packets::ClientboundTabListPacket;
use indexmap::IndexMap;
use parking_lot::Mutex;
use uuid::Uuid;

use crate::session::form::Form;
use crate::session::GeyserSession;
use crate::text::{MinecraftLocale, DARK_GRAY, GRAY};
use crate::translator::text::convert_message;
use crate::translator::text_budget::TextBudget;
use crate::util::player_list_utils::get_player_xuid;

/// Java shows as many
const MAX_SHOWN: usize = 80;
/// How many bytes a text of the server can have, as each player keeps them. Longer ones are left out.
const MAX_NAME: usize = 8 * 1024;
const MAX_HEADER: usize = 32 * 1024;

/// What the server says about the list. Geyser doesn't need it, so it is only kept if the list can be opened.
#[derive(Default)]
pub(crate) struct PlayerList(Mutex<State>);

#[derive(Default)]
struct State {
    players: IndexMap<Uuid, Player>,
    header: String,
    footer: String,
}

#[derive(Default, Clone)]
struct Player {
    name: String,
    /// A component in JSON
    display_name: Option<String>,
    latency: i32,
    order: i32,
    is_spectator: bool,
    is_listed: bool,
}

impl PlayerList {
    pub(crate) fn update(&self, packet: &ClientboundPlayerInfoUpdatePacket) {
        let actions = &packet.actions;
        let mut state = self.0.lock();
        for entry in &packet.entries {
            if actions.has_add_player() {
                let name = entry.name.clone().unwrap_or_default();
                state.players.entry(entry.profile_id).or_insert_with(|| Player { name, ..Player::default() });
            }
            let Some(player) = state.players.get_mut(&entry.profile_id) else { continue };
            let PlayerListEntry { listed, latency, list_order, game_mode, display_name, .. } = entry;
            if actions.has_update_listed() {
                player.is_listed = *listed;
            }
            if actions.has_update_latency() {
                player.latency = *latency;
            }
            if actions.has_update_list_order() {
                player.order = *list_order;
            }
            if actions.has_update_game_mode() {
                player.is_spectator = *game_mode == GameMode::Spectator;
            }
            if actions.has_update_display_name() {
                player.display_name = display_name.clone().filter(|name| name.len() <= MAX_NAME);
            }
        }
    }

    pub(crate) fn remove(&self, players: &[Uuid]) {
        let mut state = self.0.lock();
        for player in players {
            state.players.swap_remove(player);
        }
    }

    pub(crate) fn clear(&self) {
        *self.0.lock() = State::default();
    }

    pub(crate) fn set_texts(&self, packet: ClientboundTabListPacket) {
        let text = |text: String| if text.len() <= MAX_HEADER { text } else { String::new() };
        let mut state = self.0.lock();
        state.header = text(packet.header);
        state.footer = text(packet.footer);
    }
}

pub(super) fn open(session: &GeyserSession) {
    TextBudget::FORM.run(|| build_and_send(session));
}

fn build_and_send(session: &GeyserSession) {
    let Some(list) = &session.extras().player_list else { return };
    let (mut players, texts) = {
        let state = list.0.lock();
        let listed = state.players.iter().filter(|(_, player)| player.is_listed);
        let players: Vec<_> = listed.map(|(uuid, player)| (*uuid, player.clone())).collect();
        (players, [state.header.clone(), state.footer.clone()])
    };

    let locale = session.locale();
    let ping = MinecraftLocale::get_locale_string("multiplayer.status.ping", &locale);
    let mut form = Form::simple(&MinecraftLocale::get_locale_string("key.playerlist", &locale))
        .content(&texts.map(|text| convert_message(&text, &locale)).join("\n\n"));
    {
        let scoreboard = session.scoreboard();
        let teams: HashMap<_, _> = scoreboard.teams().map(|(name, team)| (Arc::as_ptr(team), name)).collect();
        let team_of = |name: &str| scoreboard.team_for(name);
        // In the order of Java
        players.sort_by_cached_key(|(_, player)| {
            let team = team_of(&player.name).and_then(|team| teams.get(&Arc::as_ptr(team)).copied());
            let team = team.unwrap_or_default().to_owned();
            (-i64::from(player.order), player.is_spectator, team, player.name.to_lowercase())
        });
        players.truncate(MAX_SHOWN);
        for (_, player) in &players {
            let name = match (&player.display_name, team_of(&player.name)) {
                (Some(name), _) => convert_message(name, &locale),
                (None, Some(team)) => team.display_name(&player.name),
                (None, None) => player.name.clone(),
            };
            // Gray can't be read on a button
            let name = name.replace(GRAY, DARK_GRAY);
            form = form.button(&format!("{name}\n{DARK_GRAY}{}", ping.replace("%s", &player.latency.to_string())));
        }
    }
    session.send_form(form.on_button(move |session, button| {
        let Some((uuid, _)) = button.and_then(|button| players.get(button)) else { return };
        let xuid = get_player_xuid(session, *uuid);
        if xuid.is_empty() {
            // A player of Java Edition has no profile. The list stays, with the newest pings
            open(session);
        } else {
            session.send_packet(&ShowProfilePacket { xuid });
        }
    }));
}
