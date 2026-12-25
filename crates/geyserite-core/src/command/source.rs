//! Who runs a command.
//!
//! Ported from: org/geysermc/geyser/command/GeyserCommandSource.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/GeyserCommandSource.java

use std::sync::{Arc, LazyLock};

use geyserite_api::{CommandSource, GeyserConnection};
use uuid::Uuid;

use crate::geyser::Geyser;
use crate::session::lifecycle::SessionConnection;
use crate::session::GeyserSession;
use crate::text::GeyserLocale;

/// A [`CommandSource`] with what only Geyser itself needs of it.
pub trait GeyserCommandSource: CommandSource {
    /// The player, if it is one on this Geyser.
    fn session(&self) -> Option<Arc<GeyserSession>> {
        None
    }

    /// Sends a text of the Geyser translations.
    fn send_locale_string(&self, key: &str, arguments: &[&str]) {
        self.send_message(&GeyserLocale::get_player_locale_string(key, &self.locale(), arguments));
    }
}

/// The console, which may do everything and reads its answers in the log.
struct Console;

pub fn console() -> Arc<dyn GeyserCommandSource> {
    static CONSOLE: LazyLock<Arc<Console>> = LazyLock::new(|| Arc::new(Console));
    CONSOLE.clone()
}

impl CommandSource for Console {
    fn name(&self) -> String {
        "CONSOLE".to_owned()
    }

    fn send_message(&self, message: &str) {
        tracing::info!("{message}");
    }

    fn is_console(&self) -> bool {
        true
    }

    fn player_uuid(&self) -> Option<Uuid> {
        None
    }

    fn connection(&self) -> Option<Arc<dyn GeyserConnection>> {
        None
    }

    fn locale(&self) -> String {
        GeyserLocale::get_default_locale()
    }

    fn has_permission(&self, _: &str) -> bool {
        true
    }
}

impl GeyserCommandSource for Console {}

impl CommandSource for GeyserSession {
    fn name(&self) -> String {
        self.bedrock_username()
    }

    fn send_message(&self, message: &str) {
        GeyserSession::send_message(self, message);
    }

    fn is_console(&self) -> bool {
        false
    }

    fn player_uuid(&self) -> Option<Uuid> {
        Some(GeyserSession::player_uuid(self))
    }

    fn connection(&self) -> Option<Arc<dyn GeyserConnection>> {
        self.get_arc().map(|session| Arc::new(SessionConnection::new(session)) as Arc<dyn GeyserConnection>)
    }

    fn locale(&self) -> String {
        GeyserSession::locale(self)
    }

    /// Nobody has a permission before the commands are there, which is before anyone can join.
    fn has_permission(&self, permission: &str) -> bool {
        Geyser::try_instance()
            .and_then(Geyser::command_registry)
            .is_some_and(|registry| registry.has_permission(self, permission))
    }
}

impl GeyserCommandSource for GeyserSession {
    fn session(&self) -> Option<Arc<GeyserSession>> {
        self.get_arc()
    }
}
