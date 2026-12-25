//! The way of an extension into Geyser
//!
//! Ported from: org/geysermc/geyser/api/GeyserApi.java
//! Ported from: org/geysermc/geyser/api/BuildData.java
//! Ported from: org/geysermc/api/GeyserApiBase.java
//! Ported from: org/geysermc/api/Geyser.java
//! Link: https://github.com/GeyserMC/Geyser/blob/c1372cfba/api/src/main/java/org/geysermc/geyser/api/GeyserApi.java

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use uuid::Uuid;

use crate::command::CommandSource;
use crate::connection::GeyserConnection;
use crate::form::Form;
use crate::network::{BedrockListener, RemoteServer};
use crate::util::{MinecraftVersion, PlatformType};

/// Everything an extension can ask Geyser itself, see [`api`].
///
/// The events and the other extensions are not here: listening to an event is generic in Rust, so
/// both are functions of `Geyser` in `geyserite-core`. `provider` is not needed at all, because
/// the builders can be made directly.
pub trait GeyserApi: Send + Sync {
    /// Finds a player by their UUID on the Java server.
    fn connection_by_uuid(&self, uuid: Uuid) -> Option<Arc<dyn GeyserConnection>>;

    /// Finds a player by the id of their Xbox account.
    fn connection_by_xuid(&self, xuid: &str) -> Option<Arc<dyn GeyserConnection>>;

    /// All players that are on a Java server
    fn online_connections(&self) -> Vec<Arc<dyn GeyserConnection>>;

    fn online_connections_count(&self) -> usize {
        self.online_connections().len()
    }

    /// Whether a player of the Java server plays through Geyser
    fn is_bedrock_player(&self, uuid: Uuid) -> bool {
        self.connection_by_uuid(uuid).is_some()
    }

    /// Shows a window to a player. Returns whether there is one with this UUID.
    fn send_form(&self, uuid: Uuid, form: Form) -> bool {
        let connection = self.connection_by_uuid(uuid);
        connection.map(|connection| connection.send_form(form)).is_some()
    }

    /// Sends a player to another Bedrock server. Returns whether there is one with this UUID.
    fn transfer(&self, uuid: Uuid, address: &str, port: u16) -> Result<bool, String> {
        let connection = self.connection_by_uuid(uuid);
        connection.map(|connection| connection.transfer(address, port)).transpose().map(|sent| sent.is_some())
    }

    /// What Java names of Bedrock players start with. Only Floodgate has that.
    fn username_prefix(&self) -> Option<String> {
        None
    }

    /// The Java server of the config, which players join if no extension changes it
    fn default_remote_server(&self) -> RemoteServer;

    /// Where Bedrock players join
    fn bedrock_listener(&self) -> BedrockListener;

    /// The folder with the config
    fn config_directory(&self) -> PathBuf;

    /// The folder with the resource packs
    fn pack_directory(&self) -> PathBuf;

    fn platform_type(&self) -> PlatformType;

    /// The version of Java that Geyser joins servers with
    fn supported_java_version(&self) -> MinecraftVersion;

    /// The versions of Bedrock that can join
    fn supported_bedrock_versions(&self) -> Vec<MinecraftVersion>;

    /// Runs commands as the console.
    fn console_command_source(&self) -> Arc<dyn CommandSource>;

    /// The version of the API of Java Geyser that this one is made after
    fn geyser_api_version(&self) -> &'static str {
        GEYSER_API_VERSION
    }
}

/// Extensions can ask for this version or an older one
pub const GEYSER_API_VERSION: &str = "2.13.0";

static API: OnceLock<&'static dyn GeyserApi> = OnceLock::new();

/// Geyser, `None` before it started
pub fn api() -> Option<&'static dyn GeyserApi> {
    API.get().copied()
}

/// Lets [`api`] return Geyser from now on. Only the first call counts.
pub fn set_api(api: &'static dyn GeyserApi) {
    API.get_or_init(|| api);
}
