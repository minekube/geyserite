//! Resource pack loader
//!
//! Ported from: org/geysermc/geyser/registry/loader/ResourcePackLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/loader/ResourcePackLoader.java

use crate::event::r#type::GeyserDefineResourcePacksEventImpl;
use crate::pack::path::GeyserPathPackCodec;
use crate::pack::url::GeyserUrlPackCodec;
use crate::pack::{GeyserResourcePack, GeyserResourcePackManifest, ResourcePackHolder};
use crate::registry::Registries;
use crate::session::GeyserSession;
use crate::text::GeyserLocale;
use crate::util::WebUtils;
use crate::GeyserImpl;
#[allow(deprecated)]
use geyserite_api::event::lifecycle::GeyserLoadResourcePacksEvent;
use geyserite_api::pack::{PathPackCodec, ResourcePackManifest, UrlPackCodec};
use geyserite_api::EventBus;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};
use uuid::Uuid;
use zip::ZipArchive;

/// Cached failed remote packs with expiration
static CACHED_FAILED_PACKS: once_cell::sync::Lazy<
    Arc<Mutex<HashMap<String, (Box<dyn UrlPackCodec + Send + Sync>, SystemTime)>>>,
> = once_cell::sync::Lazy::new(|| Arc::new(Mutex::new(HashMap::new())));

/// Show resource pack length warning
const SHOW_RESOURCE_PACK_LENGTH_WARNING: bool = true;

/// Cache expiration time (15 minutes)
const CACHE_EXPIRATION: Duration = Duration::from_secs(15 * 60);

/// Loads resource packs within a directory
pub struct ResourcePackLoader;

impl ResourcePackLoader {
    /// Checks if a path matches the pack pattern (.zip or .mcpack)
    pub fn is_pack_file(path: &Path) -> bool {
        path.extension()
            .and_then(|s| s.to_str())
            .map(|ext| ext == "zip" || ext == "mcpack")
            .unwrap_or(false)
    }

    /// Loop through the packs directory and locate valid resource pack files
    pub fn load(directory: &Path) -> HashMap<Uuid, ResourcePackHolder> {
        let pack_map = HashMap::new();

        if !directory.exists() {
            if let Err(e) = fs::create_dir_all(directory) {
                GeyserImpl::instance()
                    .logger()
                    .error(&format!("Could not create packs directory: {}", e));
            }
        }

        let mut resource_packs = Vec::new();

        match fs::read_dir(directory) {
            Ok(entries) => {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() && Self::is_pack_file(&path) {
                        resource_packs.push(path);
                    }
                }
            }
            Err(e) => {
                GeyserImpl::instance()
                    .logger()
                    .error(&format!("Could not list packs directory: {}", e));
            }
        }

        // Custom skull pack integration:
        // SkullResourcePackManager.create_resource_pack() generates a .mcpack file containing
        // custom skull textures for player head blocks. This requires:
        // 1. Image processing support (for texture resizing to 48x16 format)
        // 2. BlockRegistries.CUSTOM_SKULLS to be populated with skull definitions
        // 3. Template files in resources/bedrock/skull_resource_pack_files.txt
        // See SkullResourcePackManager module documentation for implementation details.

        // Fire deprecated load event
        #[allow(deprecated)]
        let mut event = GeyserLoadResourcePacksEvent::new(resource_packs.clone());
        GeyserImpl::instance().event_bus().fire(&mut event);

        let mut define_event = GeyserDefineResourcePacksEventImpl::new(pack_map);

        for path in resource_packs {
            match Self::read_pack(&path) {
                Ok(pack) => {
                    if let Err(e) = define_event.register(&pack, None) {
                        GeyserImpl::instance()
                            .logger()
                            .error(&format!("Failed to register pack {:?}: {:?}", path, e));
                    }
                }
                Err(e) => {
                    GeyserImpl::instance().logger().error(
                        &GeyserLocale::get_locale_string_log_args(
                            "geyser.resource_pack.broken",
                            &[&path.display().to_string()],
                        ),
                    );
                    GeyserImpl::instance().logger().error(&e);
                }
            }
        }

        // Load remote packs from config
        Self::load_remote_packs(&mut define_event);

        // Fire new define event (take reference for event, then consume)
        GeyserImpl::instance().event_bus().fire(&mut define_event);

        // Cleanup old remote packs
        Self::cleanup_remote_packs();

        define_event.into_packs()
    }

    /// Reads a resource pack from a file path
    ///
    /// Also searches for a .key file with the same name for content key
    pub fn read_pack(path: &Path) -> Result<GeyserResourcePack, String> {
        if !Self::is_pack_file(path) {
            return Err(format!(
                "Resource pack {:?} must be a .zip or .mcpack file!",
                path.file_name().unwrap_or_default()
            ));
        }

        let manifest = Self::read_manifest(path, &path.display().to_string())?;

        // Check for content key file
        let key_file = PathBuf::from(format!("{}.key", path.display()));
        let content_key = if key_file.exists() {
            fs::read_to_string(&key_file).unwrap_or_default()
        } else {
            String::new()
        };

        Ok(GeyserResourcePack::new(
            Arc::new(GeyserPathPackCodec::new(path.to_path_buf())),
            manifest,
            content_key,
        ))
    }

    /// Reads a resource pack from a URL codec
    pub fn read_pack_from_url(codec: &GeyserUrlPackCodec) -> Result<GeyserResourcePack, String> {
        let fallback = codec
            .fallback()
            .expect("must call create() before attempting to read the pack!");
        let path = fallback.path();
        let manifest = Self::read_manifest(path, codec.url())?;
        Ok(GeyserResourcePack::new(
            Arc::new(codec.clone()),
            manifest,
            String::new(),
        ))
    }

    /// Reads the manifest from a pack file
    fn read_manifest(
        path: &Path,
        pack_location: &str,
    ) -> Result<GeyserResourcePackManifest, String> {
        let file = File::open(path).map_err(|e| format!("Failed to open pack: {}", e))?;
        let mut archive = ZipArchive::new(file).map_err(|e| format!("Invalid ZIP file: {}", e))?;

        let mut manifest: Option<GeyserResourcePackManifest> = None;

        for i in 0..archive.len() {
            let file = archive
                .by_index(i)
                .map_err(|e| format!("Failed to read ZIP entry: {}", e))?;
            let name = file.name().to_string();

            if SHOW_RESOURCE_PACK_LENGTH_WARNING && name.len() >= 80 {
                GeyserImpl::instance().logger().warning(&format!(
                    "The resource pack {} has a file that meets or exceeds 80 characters: {} ({} chars). \
                    This will cause problems on some Bedrock platforms.",
                    pack_location, name, name.len()
                ));
            }

            if name.contains("manifest.json") {
                let mut contents = String::new();
                let mut file_ref = file;
                file_ref.read_to_string(&mut contents).ok();

                if let Ok(parsed) = serde_json::from_str::<GeyserResourcePackManifest>(&contents) {
                    // Valid manifest has a header with a UUID
                    if !parsed.header().uuid().is_nil() {
                        manifest = Some(parsed);
                        break;
                    }
                }
            }
        }

        manifest.ok_or_else(|| {
            format!(
                "{} does not contain a valid pack_manifest.json or manifest.json",
                pack_location
            )
        })
    }

    /// Loads remote resource packs from config
    fn load_remote_packs(event: &mut GeyserDefineResourcePacksEventImpl) {
        let instance = GeyserImpl::instance();
        let cached_directory = instance
            .bootstrap()
            .config_folder()
            .join("cache")
            .join("remote_packs");

        if !cached_directory.exists() {
            if let Err(e) = fs::create_dir_all(&cached_directory) {
                instance.logger().error(&format!(
                    "Could not create remote pack cache directory: {}",
                    e
                ));
                return;
            }
        }

        let remote_pack_urls = instance.config().advanced().resource_pack_urls();
        for url in remote_pack_urls {
            let mut codec = GeyserUrlPackCodec::new(url.clone());

            // Download pack synchronously using a runtime block
            // The codec's create() method expects the fallback to be set first
            let download_result = tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current()
                    .block_on(async { Self::download_pack(&url, false).await })
            });

            match download_result {
                Ok(path_codec) => {
                    // Set the fallback path codec on the URL codec
                    if let Some(path) = path_codec.path().to_str() {
                        codec = GeyserUrlPackCodec::new_with_path(url.clone(), PathBuf::from(path));
                    }

                    // Now create the pack from the codec
                    match codec.create() {
                        Ok(pack) => {
                            if let Err(e) = event.register(&pack, None) {
                                instance.logger().error(&format!(
                                    "Failed to register remote pack {}: {:?}",
                                    url, e
                                ));
                            }
                        }
                        Err(e) => {
                            instance
                                .logger()
                                .error(&GeyserLocale::get_locale_string_log_args(
                                    "geyser.resource_pack.broken",
                                    &[&url],
                                ));
                            instance.logger().error(&e);
                        }
                    }
                }
                Err(e) => {
                    instance
                        .logger()
                        .error(&GeyserLocale::get_locale_string_log_args(
                            "geyser.resource_pack.broken",
                            &[&url],
                        ));
                    instance.logger().error(&e);
                    if instance.config().debug_mode() {
                        instance.logger().debug(&format!("Download error: {}", e));
                    }
                }
            }
        }
    }

    /// Test a remote pack when a client fails to download it
    pub fn test_remote_pack(
        session: &GeyserSession,
        codec: &GeyserUrlPackCodec,
        holder: &ResourcePackHolder,
    ) {
        // Check if already cached and not expired
        {
            let cache = CACHED_FAILED_PACKS.lock().unwrap();
            if let Some((_, time)) = cache.get(codec.url()) {
                if time.elapsed().unwrap_or(Duration::MAX) < CACHE_EXPIRATION {
                    return;
                }
            }
        }

        // Record this pack as failed
        {
            let mut cache = CACHED_FAILED_PACKS.lock().unwrap();
            // Store URL string as key, with timestamp
            cache.insert(
                codec.url().to_string(),
                (
                    Box::new(codec.clone()) as Box<dyn UrlPackCodec + Send + Sync>,
                    SystemTime::now(),
                ),
            );
        }

        let device_os = session
            .client_data()
            .map(|cd| format!("{:?}", cd.device_os))
            .unwrap_or_else(|| "unknown".to_string());

        GeyserImpl::instance().logger().warning(&format!(
            "Bedrock client ({}, playing on {}) was not able to download the resource pack at {}!",
            crate::privacy::runtime_detail(&session.bedrock_username()),
            device_os,
            codec.url()
        ));

        if !Registries::resource_packs()
            .get()
            .contains_key(&holder.uuid())
        {
            GeyserImpl::instance().logger().warning(
                "Skipping remote resource pack check as pack is not present in global resource pack registry."
            );
            return;
        }

        codec.test_for_changes(holder);
    }

    /// Downloads a remote pack
    pub async fn download_pack(url: &str, force: bool) -> Result<Box<dyn PathPackCodec>, String> {
        let path = WebUtils::download_remote_pack(url, force)
            .await
            .map_err(|e| format!("Failed to download pack: {}", e))?;

        // Validate pack format
        if !Self::is_pack_file(&path) {
            return Err(format!(
                "Invalid pack format from url {}! Not a .zip or .mcpack file.",
                url
            ));
        }

        // Validate manifest exists
        let file =
            File::open(&path).map_err(|e| format!("Failed to open downloaded pack: {}", e))?;
        let mut archive = ZipArchive::new(file).map_err(|e| format!("Invalid ZIP file: {}", e))?;

        let mut has_manifest = false;
        for i in 0..archive.len() {
            if let Ok(f) = archive.by_index(i) {
                if f.name().contains("manifest.json") {
                    has_manifest = true;
                    break;
                }
            }
        }

        if !has_manifest {
            return Err(format!(
                "The pack at the url {} does not contain a manifest file!",
                url
            ));
        }

        Ok(Box::new(GeyserPathPackCodec::new(path)))
    }

    /// Clears all cached packs
    pub fn clear() {
        Registries::resource_packs().clear();
        CACHED_FAILED_PACKS.lock().unwrap().clear();
    }

    /// Cleanup old cached remote packs
    pub fn cleanup_remote_packs() {
        let cache_folder = GeyserImpl::instance()
            .bootstrap()
            .config_folder()
            .join("cache")
            .join("remote_packs");

        if !cache_folder.exists() {
            return;
        }

        let expire_time = Duration::from_secs(60 * 60); // one hour
        let mut count = 0;

        if let Ok(entries) = fs::read_dir(&cache_folder) {
            for entry in entries.flatten() {
                if let Ok(metadata) = entry.metadata() {
                    if let Ok(modified) = metadata.modified() {
                        if let Ok(elapsed) = modified.elapsed() {
                            if elapsed > expire_time {
                                let _ = fs::remove_file(entry.path());
                                count += 1;
                            }
                        }
                    }
                }
            }
        }

        if count > 0 {
            GeyserImpl::instance().logger().debug(&format!(
                "Removed {} cached resource pack files as they are no longer in use!",
                count
            ));
        }
    }
}
