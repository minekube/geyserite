//! Main Geyser API trait
//!
//! Ported from: org/geysermc/geyser/api/GeyserApi.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/GeyserApi.java

use crate::command::CommandSource;
use crate::connection::GeyserConnection;
use crate::network::{BedrockListener, RemoteServer};
use crate::util::{MinecraftVersion, PlatformType};
use std::path::PathBuf;
use uuid::Uuid;

/// Main API trait for Geyser
///
/// Provides access to all core Geyser functionality including:
/// - Connection management
/// - Extension system
/// - Event bus
/// - Server configuration
/// - Platform information
pub trait GeyserApi: Send + Sync {
    /// Gets a connection by the player's Java UUID
    ///
    /// # Arguments
    /// * `uuid` - The Java Edition player UUID
    ///
    /// # Returns
    /// The connection if found, None otherwise
    fn connection_by_uuid(&self, uuid: Uuid) -> Option<Box<dyn GeyserConnection>>;

    /// Gets a connection by the player's Xbox User ID (XUID)
    ///
    /// # Arguments
    /// * `xuid` - The Bedrock Edition Xbox User ID
    ///
    /// # Returns
    /// The connection if found, None otherwise
    fn connection_by_xuid(&self, xuid: &str) -> Option<Box<dyn GeyserConnection>>;

    /// Gets all currently online connections
    ///
    /// # Returns
    /// A vector of all active Geyser connections
    fn online_connections(&self) -> Vec<Box<dyn GeyserConnection>>;

    // Note: extension_manager() is not included in this trait because the ExtensionManager
    // API in Java returns a concrete type that would require additional trait abstractions.
    // The extension manager is accessible through the concrete Geyser implementation:
    // `Geyser::instance().extension_manager()` in geyserite-core.
    // See: org/geysermc/geyser/api/GeyserApi.java#extensionManager()

    /// Provides an implementation for the specified API type
    ///
    /// This is the provider pattern used throughout Geyser for dependency injection.
    /// Extensions can use this to get instances of builder classes and other APIs.
    ///
    /// # Type Parameters
    /// * `T` - The API trait type to get a provider for
    ///
    /// # Returns
    /// The provider instance
    ///
    /// # Errors
    /// Returns an error if there is no provider registered for the specified type
    fn provider<T: ?Sized>(&self) -> Result<Box<dyn std::any::Any>, String>;

    // Note: event_bus() is not included in this trait because Rust's EventBus trait has generic
    // methods (fire<E>, subscribe<E, F>) which makes it not dyn-compatible (object-safe).
    // The Java API returns EventBus<EventRegistrar> which works due to Java's type erasure.
    // The event bus is accessible through the concrete Geyser implementation:
    // `Geyser::instance().event_bus()` in geyserite-core.
    // See: org/geysermc/geyser/api/GeyserApi.java#eventBus()

    /// Gets the default remote server configured in the config file
    ///
    /// This is the Java Edition server that Geyser connects Bedrock clients to.
    ///
    /// # Returns
    /// Reference to the default remote server configuration
    fn default_remote_server(&self) -> &RemoteServer;

    /// Gets the Bedrock listener for client connections
    ///
    /// The listener handles incoming Bedrock Edition client connections.
    ///
    /// # Returns
    /// Reference to the Bedrock listener
    fn bedrock_listener(&self) -> &BedrockListener;

    /// Gets the path to the Geyser config directory
    ///
    /// # Returns
    /// Path to the config directory
    fn config_directory(&self) -> PathBuf;

    /// Gets the path to the Geyser packs directory
    ///
    /// Resource packs are loaded from this directory.
    ///
    /// # Returns
    /// Path to the packs directory
    fn pack_directory(&self) -> PathBuf;

    /// Gets the platform type Geyser is running on
    ///
    /// # Returns
    /// The platform type (Standalone, Spigot, BungeeCord, etc.)
    fn platform_type(&self) -> PlatformType;

    /// Gets the version of Java Edition that is supported
    ///
    /// # Returns
    /// The supported Java Edition version
    fn supported_java_version(&self) -> MinecraftVersion;

    /// Gets the list of Bedrock Edition versions that are supported
    ///
    /// # Returns
    /// Vector of supported Bedrock Edition versions
    fn supported_bedrock_versions(&self) -> Vec<MinecraftVersion>;

    /// Gets the command source for the console
    ///
    /// Used for executing commands as the console.
    ///
    /// # Returns
    /// Reference to the console command source
    fn console_command_source(&self) -> &dyn CommandSource;

    /// Gets the current Geyser API version
    ///
    /// See the [Geyser version outline](https://github.com/geysermc/api/blob/master/geyser-versioning.md)
    /// for details on the versioning scheme.
    ///
    /// # Returns
    /// The API version string
    fn geyser_api_version(&self) -> &'static str {
        env!("CARGO_PKG_VERSION")
    }
}
