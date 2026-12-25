//! Main Geyser singleton - coordinates all subsystems
//!
//! Ported from: org/geysermc/geyser/GeyserImpl.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/GeyserImpl.java

use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bedrock_protocol_rs::network::nethernet::ServerStatus;
use geyserite_api::event::lifecycle::{GeyserDefineCustomBlocksEvent, GeyserDefineCustomItemsEvent};
use geyserite_api::{
    install_custom_item_definition_provider, install_entity_definition_provider, AuthType, EventBus, EventRegistrar,
    GeyserDefineEntitiesEvent, GeyserDefineEntityPropertiesEvent, GeyserPostInitializeEvent, GeyserShutdownEvent,
    Identifier,
};
use once_cell::sync::OnceCell;
use parking_lot::{Mutex, RwLock};
use tokio::task::JoinHandle;
use tracing::{debug, error, info, warn};

use crate::bootstrap::GeyserBootstrap;
use crate::command::CommandRegistry;
use crate::config::GeyserConfig;
use crate::constants::{NAME, SAVED_AUTH_CHAINS_FILE};
use crate::entity::{BedrockEntityDefinition, BedrockEntityDefinitionRegistry, ENTITY_DEFINITIONS};
use crate::event::{GeyserEventBus, GeyserPostReloadEvent, GeyserPreInitializeEvent, GeyserPreReloadEvent};
use crate::extension::GeyserExtensionManager;
use crate::item::GeyserCustomItemDefinitionProvider;
use crate::level::bedrock_dimension::change_bedrock_nether_id;
use crate::network::{server_status, NetherNetInfo, RunningServer};
use crate::ping::{GeyserLegacyPingPassthrough, GeyserPingInfo};
use crate::privacy::{install_panic_hook, PrivacyPolicy};
use crate::registry::loader::ResourcePackLoader;
use crate::registry::mappings::built_in_mappings::BuiltInMappings;
use crate::registry::populator::custom_item::CustomItemRegistry;
use crate::registry::populator::custom_skull;
use crate::registry::{ItemRegistries, Registries};
use crate::scoreboard::ScoreboardUpdater;
use crate::session::{PendingMicrosoftAuthentication, SessionManager};
use crate::skin::provider::clean_image_cache;
use crate::skin::uploader::FloodgateSkinUploader;
use crate::text::{GeyserLocale, MinecraftLocale};
use crate::translator::inventory::{init_registry, InventoryTranslatorRegistry};
use crate::util::code_of_conduct::CodeOfConductManager;
use crate::util::floodgate::FloodgateCipher;
use crate::util::metrics::Metrics;
use crate::util::news_item::NewsItemAction;
use crate::util::{build_data, NewsHandler, VersionCheckUtils, WebUtils};

/// Global Geyser instance
static GEYSER: OnceCell<Geyser> = OnceCell::new();

/// Main Geyser coordinator - manages all subsystems
pub struct Geyser {
    /// Event bus for inter-component communication
    event_bus: Arc<GeyserEventBus>,
    /// Standalone extension manager. It is initialized before lifecycle events
    /// are fired, matching `GeyserImpl`'s extension/event ordering.
    extension_manager: GeyserExtensionManager,
    /// Bedrock definitions announced during startup and used by entity-spawn
    /// listeners to select a custom representation.
    entity_definitions: Arc<BedrockEntityDefinitionRegistry>,
    /// Definitions loaded from standalone custom mappings before the per-protocol item palettes
    /// assign their runtime IDs.
    custom_item_registry: Arc<CustomItemRegistry>,
    /// Session manager for all connected players
    session_manager: Arc<SessionManager>,
    /// Inventory translator registry (shared across all sessions)
    inventory_translator_registry: Arc<InventoryTranslatorRegistry>,
    /// What runs Geyser.
    bootstrap: Box<dyn GeyserBootstrap>,
    /// Where the files of Geyser are.
    config_folder: PathBuf,
    config: RwLock<Arc<GeyserConfig>>,
    /// Runtime source of truth for player-identifying diagnostics.
    privacy_policy: Arc<PrivacyPolicy>,
    /// Checked before anyone can join, and never read from disk for a login.
    floodgate_cipher: RwLock<Option<Arc<FloodgateCipher>>>,
    /// Starts, reloads and stops wait for each other.
    lifecycle: tokio::sync::Mutex<()>,
    started: AtomicBool,
    /// What a reload replaces.
    running: Mutex<Option<Running>>,
    command_registry: OnceCell<CommandRegistry>,
    code_of_conduct: OnceCell<Arc<CodeOfConductManager>>,
    /// The Microsoft logins to keep, by Bedrock name. They are also in a file next to the config.
    saved_auth_chains: Mutex<BTreeMap<String, String>>,
    /// Pending Microsoft authentication tasks.
    /// Caches auth tasks by XUID so users can disconnect and reconnect
    /// while their authentication is pending.
    ///
    /// Based on Java's GeyserImpl.pendingMicrosoftAuthentication
    pending_microsoft_authentication: RwLock<Arc<PendingMicrosoftAuthentication>>,
}

/// Everything between a start or a reload and the next one. What is not named elsewhere stops when it
/// is dropped.
struct Running {
    server: RunningServer,
    scoreboard_updater: ScoreboardUpdater,
    /// Asks for news until it is dropped
    _news: NewsHandler,
    ping_passthrough: Option<GeyserLegacyPingPassthrough>,
    _metrics: Option<Metrics>,
    /// Saves accepted codes of conduct and removes old images.
    housekeeping: JoinHandle<()>,
    /// Only there with Floodgate
    skin_uploader: Option<Arc<FloodgateSkinUploader>>,
}

impl Geyser {
    /// Creates the instance without starting it. There is only one, later calls return the first.
    pub fn load(bootstrap: Box<dyn GeyserBootstrap>, config: GeyserConfig) -> &'static Self {
        GEYSER.get_or_init(|| {
            let privacy_policy = Arc::new(PrivacyPolicy::new(config.log_player_ip_addresses));
            install_panic_hook(privacy_policy.clone());

            // Create pending auth cache with configured timeout
            let auth_timeout = config.pending_authentication_timeout;
            let pending_auth = PendingMicrosoftAuthentication::new_with_privacy_policy(auth_timeout, privacy_policy.clone());

            let entity_definitions = Arc::new(BedrockEntityDefinitionRegistry::new());
            for definition in ENTITY_DEFINITIONS.values() {
                let identifier = Identifier::parse(definition.identifier)
                    .expect("static vanilla entity identifier is valid");
                // Several Java entity types intentionally share one Bedrock
                // identifier (boat variants, display fallbacks). A definition
                // is registered once per Bedrock identifier, as in Java.
                let _ = entity_definitions
                    .register_vanilla(BedrockEntityDefinition::new(identifier, Vec::new()));
            }
            install_entity_definition_provider(entity_definitions.clone());
            install_custom_item_definition_provider(Arc::new(GeyserCustomItemDefinitionProvider));
            let custom_item_registry = Arc::new(CustomItemRegistry::default());

            Self {
                event_bus: Arc::new(GeyserEventBus::new()),
                extension_manager: GeyserExtensionManager::new(&bootstrap.config_folder()),
                entity_definitions,
                custom_item_registry,
                session_manager: Arc::new(SessionManager::new()),
                inventory_translator_registry: Arc::new(init_registry()),
                config_folder: bootstrap.config_folder(),
                bootstrap,
                config: RwLock::new(Arc::new(config)),
                privacy_policy,
                floodgate_cipher: RwLock::new(None),
                lifecycle: tokio::sync::Mutex::new(()),
                started: AtomicBool::new(false),
                running: Mutex::new(None),
                command_registry: OnceCell::new(),
                code_of_conduct: OnceCell::new(),
                saved_auth_chains: Mutex::default(),
                pending_microsoft_authentication: RwLock::new(Arc::new(pending_auth)),
            }
        })
    }

    /// Creates the instance in the working directory, for tests.
    pub fn init(config: GeyserConfig, floodgate_cipher: Option<FloodgateCipher>) -> &'static Self {
        struct WorkingDirectory;
        impl GeyserBootstrap for WorkingDirectory {}
        let geyser = Self::load(Box::new(WorkingDirectory), config);
        if let Some(cipher) = floodgate_cipher {
            *geyser.floodgate_cipher.write() = Some(Arc::new(cipher));
        }
        geyser
    }

    /// Get the global Geyser instance
    ///
    /// # Panics
    /// Panics if Geyser has not been initialized
    pub fn instance() -> &'static Self {
        GEYSER
            .get()
            .expect("Geyser not initialized - call Geyser::load() first")
    }

    /// Try to get the global Geyser instance
    pub fn try_instance() -> Option<&'static Self> {
        GEYSER.get()
    }

    /// Starts everything, and returns once players can join.
    pub async fn start(&'static self) -> anyhow::Result<()> {
        let _lifecycle = self.lifecycle.lock().await;
        if self.is_started() {
            warn!("{NAME} is already started");
            return Ok(());
        }
        let started_at = Instant::now();
        self.initialize().await;
        let commands = CommandRegistry::new(&self.extension_manager.extensions(), &self.event_bus, &self.config_folder);
        let commands = self.command_registry.get_or_init(|| commands);
        self.start_instance(false).await?;
        commands.register_permissions(&self.event_bus);

        let seconds = started_at.elapsed().as_secs_f64();
        let seconds = format!("{seconds:.3}").trim_end_matches('0').trim_end_matches('.').to_owned();
        info!(
            "{} {}",
            GeyserLocale::get_locale_string_log_args("geyser.core.finish.done", &[&seconds]),
            GeyserLocale::get_locale_string_log("geyser.core.finish.console")
        );
        // With Floodgate, this is probably owned by the Java server
        if self.config().remote.auth_type != AuthType::Floodgate {
            warn!("{}", GeyserLocale::get_locale_string_log("geyser.core.movement_warn"));
        }
        Ok(())
    }

    /// What only happens once, not on reloads.
    async fn initialize(&'static self) {
        GeyserLocale::finalize_default_locale(&self.config().default_locale);

        self.extension_manager.init(&self.event_bus);
        self.event_bus.fire(&mut GeyserPreInitializeEvent);

        info!("******************************************");
        info!("");
        info!("{}", GeyserLocale::get_locale_string_log_args("geyser.core.load", &[NAME, build_data::VERSION]));
        info!("");
        info!("******************************************");

        self.event_bus.fire(&mut GeyserDefineEntitiesEvent::new(self.entity_definitions.clone()));
        self.event_bus.fire(&mut GeyserDefineEntityPropertiesEvent::new(self.entity_definitions.clone()));
        self.entity_definitions.freeze();

        self.event_bus.subscribe(|event: &mut GeyserDefineCustomBlocksEvent| BuiltInMappings::register_blocks(event));
        self.event_bus.subscribe(|event: &mut GeyserDefineCustomItemsEvent| BuiltInMappings::register_items(event));

        let custom_content = self.config().gameplay.enable_custom_content;
        if custom_content {
            self.custom_item_registry.load(&self.event_bus);
        }
        // Before the blocks and the resource packs, which both depend on it
        custom_skull::populate(self).await;
        Registries::load();
        if custom_content {
            for protocol in [924, 944, 975, 1001, 2168, 2169] {
                if let Some(mappings) = ItemRegistries::get_mappings(protocol) {
                    let last_used = mappings.iter().map(|mapping| mapping.bedrock_runtime_id).max().unwrap_or(0);
                    self.custom_item_registry.freeze_for_protocol(protocol, last_used + 1);
                }
            }
        }

        // English is the fallback for every player, whatever the default locale is
        let config_folder = self.config_folder();
        crate::skin::provided::load(config_folder);
        if let Err(error) = MinecraftLocale::ensure_en_us(config_folder) {
            warn!(%error, "Unable to initialize the en_us Minecraft locale cache");
        }
        tokio::spawn(async move {
            if let Err(error) = crate::util::asset_utils::prepare_locales(config_folder).await {
                warn!(%error, "Unable to download the Minecraft translations");
            }
        });
    }

    /// The part of the start that a reload repeats.
    async fn start_instance(&'static self, reloading: bool) -> anyhow::Result<()> {
        let mut config = (*self.config()).clone();
        if reloading {
            // The default locale in the config might have changed
            GeyserLocale::finalize_default_locale(&config.default_locale);
        }
        let config_folder = self.config_folder();
        let code_of_conduct =
            self.code_of_conduct.get_or_init(|| Arc::new(CodeOfConductManager::load(config_folder))).clone();

        Registries::resource_packs().replace(ResourcePackLoader::load(&config_folder.join("packs")));
        Registries::load_waypoint_styles();
        warn_about(&config);

        *self.pending_microsoft_authentication.write() = Arc::new(PendingMicrosoftAuthentication::new_with_privacy_policy(
            config.pending_authentication_timeout,
            self.privacy_policy.clone(),
        ));
        // The Nether gets the id of the End, where building above y 127 works
        change_bedrock_nether_id(config.gameplay.nether_roof_workaround);

        // 0 stands for the port Geyser listens on
        if config.advanced.bedrock.broadcast_port == 0 {
            config.advanced.bedrock.broadcast_port = config.bedrock.port;
        }
        find_java_server(&mut config).await;
        check_haproxy_target(&config).await?;
        *self.floodgate_cipher.write() = self.read_floodgate_key(&config)?.map(Arc::new);
        self.load_saved_auth_chains(&config);
        self.set_config(config);
        let config = self.config();

        let cache_images = config.advanced.cache_images;
        let validates_logins = config.advanced.bedrock.validate_bedrock_login;
        let scoreboard_updater = ScoreboardUpdater::start(self.session_manager.clone())?;
        let server = match RunningServer::start(self, &config).await {
            Ok(server) => server,
            Err(error) => {
                scoreboard_updater.shutdown();
                return Err(error);
            }
        };
        let news = NewsHandler::start(build_data::BRANCH, build_data::build_number());
        news.handle_news(NewsItemAction::OnServerStarted);
        *self.running.lock() = Some(Running {
            server,
            scoreboard_updater,
            _news: news,
            ping_passthrough: GeyserLegacyPingPassthrough::init(config.clone()),
            _metrics: Metrics::start(self, config.clone()),
            housekeeping: tokio::spawn(async move {
                tokio::join!(
                    save_regularly(code_of_conduct),
                    clean_image_cache(self.config_folder(), cache_images)
                );
            }),
            skin_uploader: (self.floodgate_cipher().is_some() && validates_logins).then(FloodgateSkinUploader::start),
        });
        self.started.store(true, Ordering::Release);

        if reloading {
            self.event_bus.fire(&mut GeyserPostReloadEvent);
        } else {
            self.event_bus.fire(&mut GeyserPostInitializeEvent);
        }
        if config.notify_on_new_bedrock_update {
            VersionCheckUtils::check_for_geyser_update(crate::command::console);
        }
        Ok(())
    }

    /// Disconnects everyone and frees the ports.
    async fn disable(&self) {
        info!("{}", GeyserLocale::get_locale_string_log("geyser.core.shutdown"));
        let players = self.session_manager.total_count();
        if players > 0 {
            info!("{}", GeyserLocale::get_locale_string_log_args("geyser.core.shutdown.kick.log", &[&players.to_string()]));
            self.session_manager.disconnect_all("geyser.core.shutdown.kick.message").await;
            info!("{}", GeyserLocale::get_locale_string_log("geyser.core.shutdown.kick.done"));
        }

        let running = self.running.lock().take();
        if let Some(running) = running {
            running.housekeeping.abort();
            running.scoreboard_updater.shutdown();
            if let Some(uploader) = running.skin_uploader {
                uploader.close();
            }
            running.server.shutdown().await;
        }
        ResourcePackLoader::clear();
        Registries::clear_waypoint_styles();
        if let Some(code_of_conduct) = self.code_of_conduct.get() {
            code_of_conduct.save();
        }
        self.started.store(false, Ordering::Release);
    }

    /// Stops everything for good.
    pub async fn shutdown(&self) {
        let _lifecycle = self.lifecycle.lock().await;
        if self.is_started() {
            self.disable().await;
        }
        self.event_bus.fire(&mut GeyserShutdownEvent);
        self.extension_manager.disable_extensions();
        info!("{}", GeyserLocale::get_locale_string_log("geyser.core.shutdown.done"));
    }

    /// Reads the config again and starts over with it. A config that cannot be read changes nothing.
    pub async fn reload(&'static self) -> anyhow::Result<()> {
        let _lifecycle = self.lifecycle.lock().await;
        let config = self.bootstrap.load_config()?;
        self.event_bus.fire(&mut GeyserPreReloadEvent);
        self.disable().await;
        self.bootstrap.set_debug(config.debug_mode, config.advanced.bedrock.nethernet_debug);
        self.set_config(config);
        self.start_instance(true).await
    }

    /// The key that Floodgate, or Gate, encrypts with too. Its path is relative to the config. Errors
    /// name neither the key nor the path.
    fn read_floodgate_key(&self, config: &GeyserConfig) -> anyhow::Result<Option<FloodgateCipher>> {
        if config.remote.auth_type != AuthType::Floodgate {
            return Ok(None);
        }
        let key = std::fs::read(self.config_folder().join(&config.advanced.floodgate_key_file))
            .map_err(|_| anyhow::anyhow!("Floodgate key could not be loaded"))?;
        let cipher = FloodgateCipher::new(&key).map_err(|_| anyhow::anyhow!("Floodgate key is invalid"))?;
        debug!("Loaded Floodgate key!");
        Ok(Some(cipher))
    }

    /// Get the event bus
    pub fn event_bus(&self) -> &Arc<GeyserEventBus> {
        &self.event_bus
    }

    /// The standalone extension manager initialized with this Geyser runtime.
    pub fn extension_manager(&self) -> &GeyserExtensionManager {
        &self.extension_manager
    }

    /// Entity definitions frozen before the first Bedrock session is accepted.
    pub fn entity_definitions(&self) -> &Arc<BedrockEntityDefinitionRegistry> {
        &self.entity_definitions
    }

    /// Standalone custom-item definitions and their per-protocol runtime IDs.
    pub fn custom_item_registry(&self) -> &Arc<CustomItemRegistry> {
        &self.custom_item_registry
    }

    /// Get the session manager
    pub fn session_manager(&self) -> &Arc<SessionManager> {
        &self.session_manager
    }

    /// Get the inventory translator registry
    pub fn inventory_translator_registry(&self) -> &Arc<InventoryTranslatorRegistry> {
        &self.inventory_translator_registry
    }

    /// Uploads the skins of Bedrock players for Java players, if the server has Floodgate
    pub fn skin_uploader(&self) -> Option<Arc<FloodgateSkinUploader>> {
        self.running.lock().as_ref()?.skin_uploader.clone()
    }

    /// The current configuration. A reload replaces it.
    pub fn config(&self) -> Arc<GeyserConfig> {
        self.config.read().clone()
    }

    pub fn set_config(&self, config: GeyserConfig) {
        self.privacy_policy.update(config.log_player_ip_addresses);
        *self.config.write() = Arc::new(config);
    }

    /// The folder of the config, which also has the packs, the extensions and the caches.
    pub fn config_folder(&self) -> &Path {
        &self.config_folder
    }

    pub fn bootstrap(&self) -> &dyn GeyserBootstrap {
        &*self.bootstrap
    }

    /// Get the shared, atomically updatable diagnostics privacy policy.
    pub(crate) fn privacy_policy(&self) -> &Arc<PrivacyPolicy> {
        &self.privacy_policy
    }

    pub fn floodgate_cipher(&self) -> Option<Arc<FloodgateCipher>> {
        self.floodgate_cipher.read().clone()
    }

    /// Whether players can join.
    pub fn is_started(&self) -> bool {
        self.started.load(Ordering::Acquire)
    }

    /// The last answer of the Java server to a ping, if the config passes it through.
    pub fn ping_information(&self) -> Option<GeyserPingInfo> {
        self.running.lock().as_ref()?.ping_passthrough.as_ref()?.ping_information()
    }

    /// How many connections were attempted since the last start or reload.
    pub fn connection_attempts(&self) -> u32 {
        self.running.lock().as_ref().map_or(0, |running| running.server.connection_attempts())
    }

    /// What clients see of this server before they join.
    pub fn server_status(&self, address: SocketAddr) -> ServerStatus {
        server_status(self, address)
    }

    /// How NetherNet runs, if it does.
    pub fn nethernet(&self) -> Option<NetherNetInfo> {
        self.running.lock().as_ref()?.server.nethernet().cloned()
    }

    /// The commands, once Geyser is started.
    pub fn command_registry(&self) -> Option<&CommandRegistry> {
        self.command_registry.get()
    }

    /// The codes of conduct players accepted, once Geyser is started.
    pub fn code_of_conduct(&self) -> Option<&Arc<CodeOfConductManager>> {
        self.code_of_conduct.get()
    }

    /// The Microsoft login that was kept for a player with this Bedrock name.
    pub fn auth_chain_for(&self, bedrock_username: &str) -> Option<String> {
        self.saved_auth_chains.lock().get(bedrock_username).cloned()
    }

    /// Keeps a Microsoft login, if the config lists the player in `saved-user-logins`.
    pub fn save_auth_chain(&self, bedrock_username: &str, auth_chain: String) {
        if !self.config().saved_user_logins.iter().any(|name| name == bedrock_username) {
            return;
        }
        let mut chains = self.saved_auth_chains.lock();
        if chains.get(bedrock_username) != Some(&auth_chain) {
            chains.insert(bedrock_username.to_owned(), auth_chain);
            self.write_auth_chains(&chains);
        }
    }

    /// Forgets a login that Microsoft no longer accepts.
    pub fn remove_auth_chain(&self, bedrock_username: &str) {
        let mut chains = self.saved_auth_chains.lock();
        if chains.remove(bedrock_username).is_some() {
            self.write_auth_chains(&chains);
        }
    }

    fn load_saved_auth_chains(&self, config: &GeyserConfig) {
        let mut chains = self.saved_auth_chains.lock();
        chains.clear();
        let file = self.config_folder().join(SAVED_AUTH_CHAINS_FILE);
        if config.remote.auth_type != AuthType::Online || !file.exists() {
            return;
        }
        let read = std::fs::read_to_string(&file)
            .map_err(anyhow::Error::from)
            .and_then(|json| Ok(serde_json::from_str::<BTreeMap<String, String>>(&json)?));
        match read {
            Ok(mut saved) => {
                let before = saved.len();
                saved.retain(|name, _| config.saved_user_logins.contains(name));
                *chains = saved;
                if chains.len() != before {
                    // Purge the names that are no longer listed
                    self.write_auth_chains(&chains);
                }
            }
            Err(error) => error!("Cannot load saved user tokens! {error}"),
        }
    }

    fn write_auth_chains(&self, chains: &BTreeMap<String, String>) {
        let file = self.config_folder().join(SAVED_AUTH_CHAINS_FILE);
        let written = serde_json::to_vec(chains)
            .map_err(anyhow::Error::from)
            .and_then(|json| Ok(crate::util::file_utils::write_private(&file, &json)?));
        if let Err(error) = written {
            error!("Unable to write saved refresh tokens! {error}");
        }
    }

    /// Microsoft logins that go on while the player reconnects.
    pub fn pending_microsoft_authentication(&self) -> Arc<PendingMicrosoftAuthentication> {
        self.pending_microsoft_authentication.read().clone()
    }
}

/// Warns about options that users might have turned on without needing them.
fn warn_about(config: &GeyserConfig) {
    let bedrock = &config.advanced.bedrock;
    if bedrock.use_haproxy_protocol() {
        warn!("Geyser is configured to expect HAProxy protocol for incoming Bedrock connections.");
        warn!("If you do not know what this is, open the Geyser config, and empty \"haproxy-protocol-whitelisted-ips\" under the \"advanced/bedrock\" section.");
    }
    if !bedrock.webrtc_proxy_protocol_relays.is_empty() {
        warn!("Geyser is configured to expect PROXY protocol on the WebRTC port, so players can only reach NetherNet through the relays in \"webrtc-proxy-protocol-relays\".");
        warn!("If you do not know what this is, open the Geyser config, and empty \"webrtc-proxy-protocol-relays\" under the \"advanced/bedrock\" section.");
    }
    if config.advanced.java.use_haproxy_protocol {
        warn!("Geyser is configured to use proxy protocol when connecting to the Java server.");
        warn!("If you do not know what this is, open the Geyser config, and set \"use-haproxy-protocol\" under the \"advanced/java\" section to \"false\".");
    }
    if !bedrock.validate_bedrock_login {
        error!("XBOX AUTHENTICATION IS DISABLED ON THIS GEYSER INSTANCE!");
        error!("While this allows using Bedrock edition proxies, it also opens up the ability for hackers to connect with any username they choose.");
        error!("To change this, set \"validate-bedrock-login\" to \"true\" in Geyser's config file.");
    }
}

/// Follows the SRV record of the Java server's host name, if it has one.
async fn find_java_server(config: &mut GeyserConfig) {
    let address = &config.remote.address;
    if address.parse::<IpAddr>().is_ok() || address.eq_ignore_ascii_case("localhost") {
        return;
    }
    if let Some(record) = WebUtils::find_srv_record(address).await {
        debug!("Found an SRV record of the Java server");
        config.remote.address = record.target;
        config.remote.port = record.port;
    }
}

/// The address of a player in the HAProxy protocol is believed without a check, so it is only sent to
/// a server on the same machine. A player would be refused later, this tells it at the start.
async fn check_haproxy_target(config: &GeyserConfig) -> anyhow::Result<()> {
    if !config.advanced.java.use_haproxy_protocol {
        return Ok(());
    }
    // A name that can't be found now could be there when a player joins
    let Ok(mut addresses) = tokio::net::lookup_host((config.remote.address.as_str(), config.remote.port)).await else {
        return Ok(());
    };
    anyhow::ensure!(
        addresses.all(|address| address.ip().is_loopback()),
        "\"advanced.java.use-haproxy-protocol\" only works with a Java server or Gate on the same machine. Set the \
         address in the \"java\" section to 127.0.0.1, or turn the option off."
    );
    Ok(())
}

/// Ported from: the end of `GeyserImpl.startInstance`
async fn save_regularly(code_of_conduct: Arc<CodeOfConductManager>) {
    let mut minutes = tokio::time::interval(Duration::from_secs(5 * 60));
    loop {
        minutes.tick().await;
        code_of_conduct.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn haproxy_needs_a_java_server_on_this_machine() {
        let mut config = GeyserConfig::default();
        config.remote.port = 25565;
        config.remote.address = "192.0.2.1".to_owned();
        config.advanced.java.use_haproxy_protocol = false;
        assert!(check_haproxy_target(&config).await.is_ok());

        config.advanced.java.use_haproxy_protocol = true;
        let error = check_haproxy_target(&config).await.unwrap_err().to_string();
        assert!(error.contains("advanced.java.use-haproxy-protocol"), "{error}");

        config.remote.address = "127.0.0.1".to_owned();
        assert!(check_haproxy_target(&config).await.is_ok());
    }
}
