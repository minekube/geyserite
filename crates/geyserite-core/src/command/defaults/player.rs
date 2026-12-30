//! What players use on themselves.
//!
//! Ported from: org/geysermc/geyser/command/defaults/OffhandCommand.java
//! Ported from: org/geysermc/geyser/command/defaults/SettingsCommand.java
//! Ported from: org/geysermc/geyser/command/defaults/StatisticsCommand.java
//! Ported from: org/geysermc/geyser/command/defaults/AdvancementsCommand.java
//! Ported from: org/geysermc/geyser/command/defaults/AdvancedTooltipsCommand.java
//! Ported from: org/geysermc/geyser/command/defaults/PingCommand.java
//! Ported from: org/geysermc/geyser/command/defaults/CustomOptionsCommand.java
//! Ported from: org/geysermc/geyser/command/defaults/QuickActionsCommand.java
//! Ported from: org/geysermc/geyser/command/defaults/GameruleCommand.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/command/defaults

use geyserite_api::TriState;

use crate::command::GeyserCommand;
use crate::session::GeyserSession;
use crate::text::{GeyserLocale, MinecraftLocale, BOLD, RESET, YELLOW};
use crate::translator::inventory::PlayerInventoryTranslator;
use crate::util::settings_utils;

pub fn offhand() -> GeyserCommand {
    command("offhand", GeyserSession::request_offhand_swap)
}

pub fn settings() -> GeyserCommand {
    command("settings", |session| session.send_form(settings_utils::build_form(session)))
}

pub fn statistics() -> GeyserCommand {
    command("statistics", show_statistics)
}

pub(crate) fn show_statistics(session: &GeyserSession) {
    session.set_waiting_for_statistics(true);
    session.request_statistics();
}

pub fn advancements() -> GeyserCommand {
    command("advancements", |session| session.advancements_cache().show(session))
}

pub fn tooltips() -> GeyserCommand {
    let mut command = command("tooltips", toggle_tooltips);
    command.description = "geyser.commands.advancedtooltips.desc".to_owned();
    command
}

pub(crate) fn toggle_tooltips(session: &GeyserSession) {
    let shown = !session.advanced_tooltips();
    session.set_advanced_tooltips(shown);

    let locale = session.locale();
    let state = if shown { "debug.advanced_tooltips.on" } else { "debug.advanced_tooltips.off" };
    session.send_message(&format!(
        "{BOLD}{YELLOW}{} {RESET}{}",
        MinecraftLocale::get_locale_string("debug.prefix", &locale),
        MinecraftLocale::get_locale_string(state, &locale)
    ));
    PlayerInventoryTranslator.update_inventory(session);
}

pub fn ping() -> GeyserCommand {
    command("ping", |session| {
        let ping = session.ping().to_string();
        send(session, "geyser.commands.ping.message", &[&ping]);
    })
}

pub fn options() -> GeyserCommand {
    command("options", |session| {
        session.open_pause_screen_additions();
        if !session.has_form_open() {
            send(session, "geyser.commands.options.fail", &[]);
        }
    })
}

pub fn quick_actions() -> GeyserCommand {
    command("quickactions", |session| {
        session.open_quick_actions();
        if !session.has_form_open() {
            send(session, "geyser.commands.quickactions.fail", &[]);
        }
    })
}

pub fn gamerules() -> GeyserCommand {
    let mut command = command("gamerules", |session| session.game_rule_handler().request_gamerules(session));
    command.permission_default = Some(TriState::NotSet);
    command
}

/// A command that every player on this Geyser may use on themselves.
fn command(name: &str, execute: impl Fn(&GeyserSession) + Send + Sync + 'static) -> GeyserCommand {
    let description = format!("geyser.commands.{name}.desc");
    let permission = format!("geyser.command.{name}");
    GeyserCommand::new(name, &description, &permission, Some(TriState::True), move |context| {
        if let Some(session) = context.source.session() {
            execute(&session);
        }
    })
    .bedrock_only()
}

fn send(session: &GeyserSession, key: &str, arguments: &[&str]) {
    session.send_message(&GeyserLocale::get_player_locale_string(key, &session.locale(), arguments));
}
