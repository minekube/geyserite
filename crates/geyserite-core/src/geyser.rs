//! Main Geyser singleton - coordinates all subsystems
//!
//! Ported from: org/geysermc/geyser/GeyserImpl.java
//! Ported from: org/geysermc/geyser/FloodgateKeyLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/GeyserImpl.java

use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bedrock_protocol_rs::network::nethernet::ServerStatus;
use geyserite_api::event::lifecycle::{GeyserDefineCustomBlocksEvent, GeyserDefineCustomItemsEvent};
use geyserite_api::{
    install_custom_item_definition_provider, install_entity_definition_provider, set_api, AuthType, EventBus,
    EventRegistrar, GeyserDefineEntitiesEvent, GeyserDefineEntityPropertiesEvent, GeyserPostInitializeEvent,
    GeyserPostReloadEvent, GeyserPreInitializeEvent, GeyserPreReloadEvent, GeyserShutdownEvent, Identifier,
};
use geyserite_minecraft_auth::{MsaApplicationConfig, SCOPE_OFFLINE_ACCESS};
use once_cell::sync::OnceCell;
use parking_lot::{Mutex, RwLock};
use tokio::task::JoinHandle;
use tracing::{debug, error, info, warn};

use crate::auth::prefetch_full_token_keys;
use crate::auth::saved_auth_chains::SavedAuthChains;
use crate::bootstrap::GeyserBootstrap;
use crate::command::CommandRegistry;
use crate::config::GeyserConfig;
use crate::constants::NAME;
use crate::entity::class::projectile::DANGEROUS_SKULL;
use crate::entity::{BedrockEntityDefinition, BedrockEntityDefinitionRegistry, ENTITY_DEFINITIONS};
use crate::event::GeyserEventBus;
use crate::extension::GeyserExtensionManager;
use crate::item::GeyserCustomItemDefinitionProvider;
use crate::level::bedrock_dimension::change_bedrock_nether_id;
use crate::network::{health, server_status, NetherNetInfo, RunningServer};
use crate::ping::{GeyserLegacyPingPassthrough, GeyserPingInfo};
use crate::privacy::{install_panic_hook, PrivacyPolicy};
use crate::registry::java::BuiltInJavaRegistries;
use crate::registry::loader::ResourcePackLoader;
use crate::registry::mappings::built_in_mappings::BuiltInMappings;
use crate::registry::populator::custom_item::CustomItemRegistry;
use crate::registry::populator::{custom_biome, custom_skull};
use crate::registry::{ItemRegistries, Registries};
use crate::scoreboard::ScoreboardUpdater;
use crate::session::{PendingMicrosoftAuthentication, SessionManager};
use crate::skin::provider::{clean_caches, clean_image_cache};
use crate::skin::uploader::FloodgateSkinUploader;
use crate::telemetry;
use crate::text::{GeyserLocale, MinecraftLocale};
use crate::translator::inventory::{init_registry, InventoryTranslatorRegistry};
use crate::util::code_of_conduct::CodeOfConductManager;
use crate::util::floodgate::FloodgateCipher;
use crate::util::metrics::Metrics;
use crate::util::news_item::NewsItemAction;
use crate::util::{build_data, NewsHandler, VersionCheckUtils, WebUtils};

/// Geyser's registered Microsoft Azure application client ID
const OAUTH_CLIENT_ID: &str = "204cefd1-4818-4de1-b98d-513fae875d88";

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
    /// From the beginning of a stop or reload until players can join again
    shutting_down: AtomicBool,
    lost_listener: AtomicBool,
    /// What a reload replaces.
    running: Mutex<Option<Running>>,
    /// Only there with Floodgate. Players can already join while the rest still starts.
    skin_uploader: Mutex<Option<Arc<FloodgateSkinUploader>>>,
    command_registry: OnceCell<CommandRegistry>,
    code_of_conduct: OnceCell<Arc<CodeOfConductManager>>,
    /// The Microsoft logins of the players in the config, if players need one at all
    saved_auth_chains: RwLock<Option<SavedAuthChains>>,
    /// The Microsoft logins that players didn't finish yet, which they can come back to.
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
    telemetry: Option<telemetry::Running>,
    /// Removes old images.
    housekeeping: JoinHandle<()>,
}

/// How many bytes of compressed chunks are kept for players who join one after the other at the same place. One view
/// has about 7 MB, which is too much for a small container.
fn room_for_crowds(limit: Option<u64>) -> usize {
    const SMALL_CONTAINER: u64 = 256 * 1024 * 1024;
    if limit.is_some_and(|limit| limit < SMALL_CONTAINER) {
        0
    } else {
        8 * 1024 * 1024
    }
}

/// What several players get is only compressed once, but nobody needs that for long. Without this it would stay when
/// nothing more is sent.
async fn forget_blocks() {
    loop {
        tokio::time::sleep(Duration::from_secs(10)).await;
        bedrock_protocol_rs::network::forget_old_blocks();
    }
}

fn vanilla_entity_definitions() -> BedrockEntityDefinitionRegistry {
    let entity_definitions = BedrockEntityDefinitionRegistry::new();
    // Several types of Java are the same entity on Bedrock, like all boats. Only one of them can
    // have properties.
    let (with_properties, others): (Vec<_>, Vec<_>) =
        ENTITY_DEFINITIONS.values().partition(|definition| !definition.properties.is_empty());
    let vanilla = with_properties
        .into_iter()
        .chain(others)
        .map(|definition| (definition.identifier, definition.properties.clone()))
        // This is only a metadata type in Java
        .chain([(DANGEROUS_SKULL, Vec::new())]);
    for (identifier, properties) in vanilla {
        let identifier = Identifier::parse(identifier).expect("static vanilla entity identifier is valid");
        let _ = entity_definitions.register_vanilla(BedrockEntityDefinition::new(identifier, properties));
    }
    entity_definitions
}

impl Geyser {
    /// Creates the instance without starting it. There is only one, later calls return the first.
    pub fn load(bootstrap: Box<dyn GeyserBootstrap>, config: GeyserConfig) -> &'static Self {
        let geyser = GEYSER.get_or_init(|| {
            let geyser = Self::new(bootstrap, config);
            install_panic_hook(geyser.privacy_policy.clone());
            install_entity_definition_provider(geyser.entity_definitions.clone());
            install_custom_item_definition_provider(Arc::new(GeyserCustomItemDefinitionProvider));
            geyser
        });
        set_api(geyser);
        geyser
    }

    pub(crate) fn new(bootstrap: Box<dyn GeyserBootstrap>, config: GeyserConfig) -> Self {
        let pending_logins = PendingMicrosoftAuthentication::new(config.pending_authentication_timeout);
        Self {
            event_bus: Arc::new(GeyserEventBus::new()),
            extension_manager: GeyserExtensionManager::new(&bootstrap.config_folder()),
            entity_definitions: Arc::new(vanilla_entity_definitions()),
            custom_item_registry: Arc::new(CustomItemRegistry::default()),
            session_manager: Arc::new(SessionManager::new()),
            inventory_translator_registry: Arc::new(init_registry()),
            config_folder: bootstrap.config_folder(),
            bootstrap,
            privacy_policy: Arc::new(PrivacyPolicy::new(config.log_player_ip_addresses)),
            config: RwLock::new(Arc::new(config)),
            floodgate_cipher: RwLock::new(None),
            lifecycle: tokio::sync::Mutex::new(()),
            started: AtomicBool::new(false),
            shutting_down: AtomicBool::new(false),
            lost_listener: AtomicBool::new(false),
            running: Mutex::new(None),
            skin_uploader: Mutex::new(None),
            command_registry: OnceCell::new(),
            code_of_conduct: OnceCell::new(),
            saved_auth_chains: RwLock::new(None),
            pending_microsoft_authentication: RwLock::new(Arc::new(pending_logins)),
        }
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
        GEYSER.get().expect("Geyser not initialized - call Geyser::load() first")
    }

    /// Try to get the global Geyser instance
    pub fn try_instance() -> Option<&'static Self> {
        GEYSER.get()
    }

    /// The config, or the default one without an instance, as in tests
    pub fn current_config() -> Arc<GeyserConfig> {
        Self::try_instance().map_or_else(Arc::default, Self::config)
    }

    /// The entity definitions, or only the ones of the game without an instance, as in tests
    pub fn current_entity_definitions() -> Arc<BedrockEntityDefinitionRegistry> {
        Self::try_instance()
            .map_or_else(|| Arc::new(vanilla_entity_definitions()), |geyser| geyser.entity_definitions.clone())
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
        let mut own_commands = self.bootstrap.commands();
        own_commands.extend(crate::extras::menu::commands(&self.config().extras));
        let commands = CommandRegistry::new(
            own_commands,
            &self.extension_manager.extensions(),
            &self.event_bus,
            &self.config_folder,
        );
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

        self.load_registries().await;
        crate::util::byte_store::start_file(self.config_folder());
        bedrock_protocol_rs::network::set_room_for_crowds(room_for_crowds(crate::memory::limit()));

        // English is the fallback for every player, whatever the default locale is
        let config_folder = self.config_folder();
        crate::skin::provided::load(config_folder);
        if let Err(error) = MinecraftLocale::ensure_en_us(config_folder) {
            let text = GeyserLocale::get_locale_string_log_args("geyser.locale.fail.json", &["en_us"]);
            tracing::error!("{text}: {error}");
        }
        tokio::spawn(async move {
            crate::util::asset_utils::prepare_locales(config_folder).await;
        });
    }

    /// Loads the blocks, items and everything else both games have, with what extensions and the
    /// mappings files add
    pub async fn load_registries(&self) {
        self.event_bus.subscribe(|event: &mut GeyserDefineCustomBlocksEvent| BuiltInMappings::register_blocks(event));
        self.event_bus.subscribe(|event: &mut GeyserDefineCustomItemsEvent| BuiltInMappings::register_items(event));

        let custom_content = self.config().gameplay.enable_custom_content;
        let custom_mappings = self.config_folder().join("custom_mappings");
        if custom_content {
            self.custom_item_registry.load(&custom_mappings, &self.event_bus);
        }
        // Before the blocks and the resource packs, which both depend on it
        custom_skull::populate(self).await;
        Registries::load();
        if custom_content {
            Registries::set_custom_biomes(custom_biome::define(&custom_mappings, &self.event_bus));
            ItemRegistries::set_custom_items(Arc::clone(&self.custom_item_registry));
        }
        BuiltInJavaRegistries::freeze();
    }

    /// The part of the start that a reload repeats.
    async fn start_instance(&'static self, reloading: bool) -> anyhow::Result<()> {
        let mut config = (*self.config()).clone();
        if reloading {
            // The default locale in the config might have changed
            GeyserLocale::finalize_default_locale(&config.default_locale);
        }
        if !cfg!(target_os = "linux") {
            debug!("Epoll is not available; Erosion's Unix socket handling will not work.");
        }

        self.code_of_conduct();

        // Before anybody can join
        let packs = ResourcePackLoader::load(self).await;
        Registries::resource_packs().replace(packs);
        Registries::load_waypoint_styles();
        warn_about(&config);

        // The Nether gets the id of the End, where building above y 127 works
        change_bedrock_nether_id(config.gameplay.nether_roof_workaround);

        // 0 stands for the port Geyser listens on
        if config.advanced.bedrock.broadcast_port == 0 {
            config.advanced.bedrock.broadcast_port = config.bedrock.port;
        }
        find_java_server(&mut config).await;
        let has_floodgate_key = config.remote.auth_type == AuthType::Floodgate && self.load_floodgate_key(&config);
        self.prepare_microsoft_logins(&config);
        self.set_config(config);
        let config = self.config();

        // Before the first player
        let telemetry = telemetry::Running::start(&config.telemetry);
        let cache_images = config.advanced.cache_images;
        let validates_logins = config.advanced.bedrock.validate_bedrock_login;
        let scoreboard_updater = ScoreboardUpdater::start(self.session_manager.clone())?;
        let uploader = (has_floodgate_key && validates_logins).then(FloodgateSkinUploader::start);
        let server = match self.start_server(&config, uploader).await {
            Ok(server) => server,
            Err(error) => {
                scoreboard_updater.shutdown();
                if let Some(telemetry) = telemetry {
                    telemetry.stop().await;
                }
                return Err(error);
            }
        };
        if validates_logins {
            tokio::spawn(prefetch_full_token_keys());
        }
        let probe = server.probe();
        let news = NewsHandler::start(build_data::branch(), build_data::build_number());
        news.handle_news(NewsItemAction::OnServerStarted);
        *self.running.lock() = Some(Running {
            server,
            scoreboard_updater,
            _news: news,
            ping_passthrough: GeyserLegacyPingPassthrough::init(config.clone()),
            _metrics: Metrics::start(self, config.clone()),
            telemetry,
            housekeeping: tokio::spawn(async move {
                tokio::join!(clean_image_cache(self.config_folder(), cache_images), clean_caches(), forget_blocks());
            }),
        });
        health::announce(self.config_folder(), probe);
        self.started.store(true, Ordering::Release);
        self.shutting_down.store(false, Ordering::Release);

        if reloading {
            self.event_bus.fire(&mut GeyserPostReloadEvent);
        } else {
            self.event_bus.fire(&mut GeyserPostInitializeEvent);
        }
        if config.notify_on_new_bedrock_update {
            VersionCheckUtils::check_for_geyser_update(crate::command::console);
            crate::command::tell_about_newer_version();
        }
        Ok(())
    }

    /// Lets players join, whose skins the uploader gets from the first one on.
    async fn start_server(
        &'static self,
        config: &GeyserConfig,
        uploader: Option<Arc<FloodgateSkinUploader>>,
    ) -> anyhow::Result<RunningServer> {
        *self.skin_uploader.lock() = uploader;
        let started = RunningServer::start(self, config).await;
        if started.is_err() {
            self.close_skin_uploader();
        }
        started
    }

    fn close_skin_uploader(&self) {
        let uploader = self.skin_uploader.lock().take();
        if let Some(uploader) = uploader {
            uploader.close();
        }
    }

    fn prepare_microsoft_logins(&self, config: &GeyserConfig) {
        *self.pending_microsoft_authentication.write() =
            Arc::new(PendingMicrosoftAuthentication::new(config.pending_authentication_timeout));
        // Without online mode nobody needs the file
        *self.saved_auth_chains.write() = (config.remote.auth_type == AuthType::Online)
            .then(|| SavedAuthChains::load(&self.bootstrap.saved_user_logins_folder(), &config.saved_user_logins));
    }

    /// Disconnects everyone and frees the ports, unless that takes too long `for_good`.
    async fn disable(&self, for_good: bool) {
        self.shutting_down.store(true, Ordering::Release);
        info!("{}", GeyserLocale::get_locale_string_log("geyser.core.shutdown"));
        let players = self.session_manager.size();
        if players > 0 {
            info!(
                "{}",
                GeyserLocale::get_locale_string_log_args("geyser.core.shutdown.kick.log", &[&players.to_string()])
            );
            self.session_manager.disconnect_all("geyser.core.shutdown.kick.message");
            info!("{}", GeyserLocale::get_locale_string_log("geyser.core.shutdown.kick.done"));
        }

        health::announce(self.config_folder(), None);
        self.close_skin_uploader();
        let running = self.running.lock().take();
        if let Some(running) = running {
            running.housekeeping.abort();
            running.scoreboard_updater.shutdown();
            if let Some(telemetry) = &running.telemetry {
                telemetry.shuts_down();
            }
            if for_good {
                running.server.shutdown_for_good().await;
            } else {
                running.server.shutdown().await;
            }
            // After everybody has left
            if let Some(telemetry) = running.telemetry {
                telemetry.stop().await;
            }
        }
        ResourcePackLoader::clear();
        Registries::clear_waypoint_styles();
        self.code_of_conduct().save();
        self.started.store(false, Ordering::Release);
    }

    /// Stops everything for good.
    pub async fn shutdown(&self) {
        let _lifecycle = self.lifecycle.lock().await;
        if self.is_started() {
            self.disable(true).await;
        }
        self.event_bus.fire(&mut GeyserShutdownEvent);
        self.extension_manager.disable_extensions(&self.event_bus);
        info!("{}", GeyserLocale::get_locale_string_log("geyser.core.shutdown.done"));
    }

    /// Reads the config again and starts over with it. A config that cannot be read changes nothing.
    pub async fn reload(&'static self) -> anyhow::Result<()> {
        let _lifecycle = self.lifecycle.lock().await;
        let config = self.bootstrap.load_config()?;
        self.event_bus.fire(&mut GeyserPreReloadEvent);
        self.disable(false).await;
        self.bootstrap.set_debug(config.debug_mode, config.advanced.bedrock.nethernet_debug);
        self.set_config(config);
        self.start_instance(true).await
    }

    /// Reads the key that Floodgate, or Gate, encrypts with too. Its path is relative to the config.
    /// Returns whether that worked. If not, the key from before a reload stays, and without one
    /// everybody who joins is told that it's missing.
    fn load_floodgate_key(&self, config: &GeyserConfig) -> bool {
        let file = self.config_folder().join(&config.advanced.floodgate_key_file);
        let cipher = std::fs::read(file).map_err(anyhow::Error::from).and_then(|key| Ok(FloodgateCipher::new(&key)?));
        match cipher {
            Ok(cipher) => {
                *self.floodgate_cipher.write() = Some(Arc::new(cipher));
                debug!("Loaded Floodgate key!");
                true
            }
            // The reason names neither the key nor the path
            Err(error) => {
                error!("{}: {error}", GeyserLocale::get_locale_string_log("geyser.auth.floodgate.bad_key"));
                false
            }
        }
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
        self.skin_uploader.lock().clone()
    }

    /// The current configuration. A reload replaces it.
    pub fn config(&self) -> Arc<GeyserConfig> {
        self.config.read().clone()
    }

    pub fn set_config(&self, config: GeyserConfig) {
        self.privacy_policy.update(config.log_player_ip_addresses);
        *self.config.write() = Arc::new(config);
    }

    /// The folder with the packs, the extensions, the caches and everything else that is no config.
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

    /// Ends the program, so that whatever started it can start it again. Without this it would look alive
    /// while nobody can join.
    pub(crate) fn lose_listener(&self) {
        error!("Nobody can join anymore, as a listener has stopped");
        self.lost_listener.store(true, Ordering::Release);
        self.bootstrap.stop();
    }

    /// Whether the program ends because something that players connect to stopped on its own.
    pub fn has_lost_a_listener(&self) -> bool {
        self.lost_listener.load(Ordering::Acquire)
    }

    /// Whether nobody may log in, because Geyser stops or reloads.
    pub fn is_shutting_down(&self) -> bool {
        self.shutting_down.load(Ordering::Acquire)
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
        self.running.lock().as_ref().map(|running| running.server.nethernet().clone())
    }

    /// Someone joined or left, which server lists show.
    pub(crate) fn players_changed(&self) {
        if let Some(nethernet) = self.nethernet() {
            nethernet.external.players_changed();
        }
    }

    /// The commands, once Geyser is started.
    pub fn command_registry(&self) -> Option<&CommandRegistry> {
        self.command_registry.get()
    }

    /// Which players accepted the code of conduct of a server
    pub fn code_of_conduct(&self) -> &Arc<CodeOfConductManager> {
        self.code_of_conduct.get_or_init(|| CodeOfConductManager::load(self.config_folder()))
    }

    /// As which application Geyser asks for Microsoft logins, `OAUTH_CONFIG` in Java
    pub fn oauth_config() -> MsaApplicationConfig {
        MsaApplicationConfig::new(OAUTH_CLIENT_ID, SCOPE_OFFLINE_ACCESS)
    }

    /// The Microsoft login that was kept for a player with this Bedrock name.
    pub fn auth_chain_for(&self, bedrock_username: &str) -> Option<String> {
        self.saved_auth_chains.read().as_ref()?.get(bedrock_username)
    }

    /// Keeps a Microsoft login, if the config lists the player in `saved-user-logins`.
    pub fn save_auth_chain(&self, bedrock_username: &str, auth_chain: String) {
        if !self.config().saved_user_logins.iter().any(|name| name == bedrock_username) {
            return;
        }
        if let Some(chains) = self.saved_auth_chains.read().as_ref() {
            chains.insert(bedrock_username, auth_chain);
        }
    }

    /// Microsoft logins that go on while the player reconnects.
    pub fn pending_microsoft_authentication(&self) -> Arc<PendingMicrosoftAuthentication> {
        self.pending_microsoft_authentication.read().clone()
    }
}

/// Warns about options that users might have turned on without needing them.
fn warn_about(config: &GeyserConfig) {
    for line in proxy_warnings(config, |name| std::env::var(name).ok()) {
        warn!("{line}");
    }
    if !config.advanced.bedrock.validate_bedrock_login {
        error!("XBOX AUTHENTICATION IS DISABLED ON THIS GEYSER INSTANCE!");
        error!("While this allows using Bedrock edition proxies, it also opens up the ability for hackers to connect with any username they choose.");
        error!("To change this, set \"validate-bedrock-login\" to \"true\" in Geyser's config file.");
    }
}

/// What to say about PROXY protocol being on, unless `property` says that this is known.
fn proxy_warnings(config: &GeyserConfig, property: impl Fn(&str) -> Option<String>) -> Vec<&'static str> {
    let mut warnings = Vec::new();
    // The system property `Geyser.HideProxyProtocolWarnings` in Java
    if property("GEYSER_HIDE_PROXY_PROTOCOL_WARNINGS").is_some_and(|value| value.eq_ignore_ascii_case("true")) {
        return warnings;
    }
    let bedrock = &config.advanced.bedrock;
    if bedrock.use_haproxy_protocol() {
        warnings.extend([
            "Geyser is configured to expect HAProxy protocol for incoming Bedrock connections.",
            "If you do not know what this is, open the Geyser config, and empty \"haproxy-protocol-whitelisted-ips\" under the \"advanced/bedrock\" section.",
        ]);
    }
    if !bedrock.webrtc_proxy_protocol_relays.is_empty() {
        warnings.extend([
            "Geyser is configured to expect PROXY protocol on the WebRTC port, so players can only reach NetherNet through the relays in \"webrtc-proxy-protocol-relays\".",
            "If you do not know what this is, open the Geyser config, and empty \"webrtc-proxy-protocol-relays\" under the \"advanced/bedrock\" section.",
        ]);
    }
    if config.advanced.java.use_haproxy_protocol {
        warnings.extend([
            "Geyser is configured to use proxy protocol when connecting to the Java server.",
            "If you do not know what this is, open the Geyser config, and set \"use-haproxy-protocol\" under the \"advanced/java\" section to \"false\".",
        ]);
    }
    warnings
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

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);
    impl GeyserBootstrap for Folder {
        fn config_folder(&self) -> PathBuf {
            self.0.clone()
        }
    }

    #[test]
    fn warns_about_proxies_until_told_not_to() {
        let warned = |config: &GeyserConfig, hidden: Option<&str>| {
            let warnings = proxy_warnings(config, |name| {
                assert_eq!(name, "GEYSER_HIDE_PROXY_PROTOCOL_WARNINGS");
                hidden.map(str::to_owned)
            });
            warnings.len() / 2
        };
        let mut config = GeyserConfig::default();
        assert_eq!(warned(&config, None), 0);
        config.advanced.bedrock.haproxy_protocol_whitelisted_ips = vec!["10.0.0.1".to_owned()];
        config.advanced.bedrock.webrtc_proxy_protocol_relays = vec!["10.0.0.2".to_owned()];
        config.advanced.java.use_haproxy_protocol = true;
        assert_eq!(warned(&config, None), 3);
        assert_eq!(warned(&config, Some("no")), 3);
        assert_eq!(warned(&config, Some("True")), 0);
    }

    #[tokio::test]
    async fn the_first_players_can_have_their_skins_uploaded() {
        use bedrock_protocol_rs::network::Connection;

        // NetherNet waits for this list, while RakNet has players already
        let silent = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let free = || std::net::UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let mut config = GeyserConfig::default();
        config.bedrock.address = "127.0.0.1".to_owned();
        (config.bedrock.port, config.bedrock.webrtc_port) = (free(), free());
        config.bedrock.transport = geyserite_api::Transport::Both;
        config.bedrock.signaling.stun_discovery = false;
        config.advanced.bedrock.signaling_trusted_proxies = vec![format!("http://{}/", silent.local_addr().unwrap())];
        let folder = tempfile::tempdir().unwrap();
        let geyser: &Geyser =
            Box::leak(Box::new(Geyser::new(Box::new(Folder(folder.path().to_owned())), config.clone())));

        let uploader = FloodgateSkinUploader::for_test();
        let address = config.bedrock.socket_address().unwrap();
        let starting = geyser.start_server(&config, Some(uploader.clone()));
        tokio::select! {
            _ = starting => panic!("it waits for the list"),
            joined = Connection::connect_raknet(address) => {
                joined.unwrap();
                assert!(geyser.skin_uploader().is_some());
            }
        }

        // Not if nobody can join
        let taken = std::net::TcpListener::bind(address).unwrap();
        config.bedrock.transport = geyserite_api::Transport::NetherNet;
        assert!(geyser.start_server(&config, Some(uploader.clone())).await.is_err());
        assert!(geyser.skin_uploader().is_none() && uploader.is_closed());
        drop(taken);
    }

    #[test]
    fn microsoft_logins_follow_the_config() {
        let folder = tempfile::tempdir().unwrap();
        let mut config = GeyserConfig::default();
        config.remote.auth_type = AuthType::Online;
        config.saved_user_logins = vec!["Alex".to_owned()];
        config.pending_authentication_timeout = 7;
        // What a start or a reload does with the config
        let with = |config: &GeyserConfig| {
            let geyser = Geyser::new(Box::new(Folder(folder.path().to_owned())), config.clone());
            geyser.prepare_microsoft_logins(config);
            geyser
        };

        let geyser = with(&config);
        assert_eq!(geyser.pending_microsoft_authentication().timeout(), Duration::from_secs(7));
        geyser.save_auth_chain("Alex", "login".to_owned());
        geyser.save_auth_chain("Steve", "not listed".to_owned());
        assert_eq!(geyser.auth_chain_for("Steve"), None);

        // It is there after a restart, but only as long as the config has the player
        assert_eq!(with(&config).auth_chain_for("Alex").as_deref(), Some("login"));
        config.remote.auth_type = AuthType::Offline;
        assert_eq!(with(&config).auth_chain_for("Alex"), None);
        config.remote.auth_type = AuthType::Online;
        config.saved_user_logins.clear();
        with(&config);
        config.saved_user_logins.push("Alex".to_owned());
        assert_eq!(with(&config).auth_chain_for("Alex"), None);
    }
}
