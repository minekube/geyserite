//! Utility for managing the Geyser integrated resource pack
//!
//! Ported from: org/geysermc/geyser/util/GeyserIntegratedPackUtil.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/GeyserIntegratedPackUtil.java

use crate::event::r#type::GeyserDefineResourcePacksEventImpl;
use crate::pack::GeyserResourcePack;
use crate::registry::loader::ResourcePackLoader;
use crate::GeyserImpl;
use geyserite_api::pack::option::PriorityOption;
use geyserite_api::pack::{
    PackCodec, ResourcePack, ResourcePackException, ResourcePackExceptionCause,
    ResourcePackManifestVersion,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use uuid::Uuid;

/// UUID for the optional pack (deprecated)
pub const OPTIONAL_PACK_UUID: Uuid = Uuid::from_u128(0xe5f5c938_a701_11eb_b2a3_047d7bb283ba);

/// UUID for the integrated pack
pub const INTEGRATED_PACK_UUID: Uuid = Uuid::from_u128(0x2254393d_8430_45b0_838a_bd397828c765);

/// Shared integrated pack version
static INTEGRATED_PACK_VERSION: OnceLock<Arc<ResourcePackManifestVersion>> = OnceLock::new();

/// Whether the pack is enabled
static PACK_ENABLED: AtomicBool = AtomicBool::new(false);

/// Trait for managing the Geyser integrated resource pack
pub trait GeyserIntegratedPackUtil {
    /// Gets the cache directory path
    fn cache() -> PathBuf {
        GeyserImpl::instance()
            .bootstrap()
            .config_folder()
            .join("cache")
    }

    /// Gets the integrated pack path
    fn pack_path() -> PathBuf {
        Self::cache().join("GeyserIntegratedPack.mcpack")
    }

    /// Registers the Geyser integrated pack
    ///
    /// # Arguments
    /// * `event` - The resource packs event
    fn register_geyser_pack(event: &mut GeyserDefineResourcePacksEventImpl) {
        if !GeyserImpl::instance().config().gameplay().enable_integrated_pack() {
            return;
        }

        // Create cache directory and copy pack
        match std::fs::create_dir_all(Self::cache()) {
            Ok(_) => {}
            Err(e) => {
                GeyserImpl::instance()
                    .logger()
                    .error(&format!("Could not create cache directory: {}", e));
                PACK_ENABLED.store(false, Ordering::Relaxed);
                return;
            }
        }

        // Copy the integrated pack from resources
        match GeyserImpl::instance()
            .bootstrap()
            .get_resource("GeyserIntegratedPack.mcpack")
        {
            Ok(resource_data) => {
                if let Err(e) = std::fs::write(Self::pack_path(), resource_data) {
                    GeyserImpl::instance()
                        .logger()
                        .error(&format!("Could not copy over Geyser integrated resource pack: {}", e));
                    PACK_ENABLED.store(false, Ordering::Relaxed);
                    return;
                }
            }
            Err(e) => {
                GeyserImpl::instance()
                    .logger()
                    .error(&format!("Could not find Geyser integrated resource pack: {}", e));
                PACK_ENABLED.store(false, Ordering::Relaxed);
                return;
            }
        }

        // Load the pack
        let integrated = match ResourcePackLoader::read_pack(&Self::pack_path()) {
            Ok(pack) => pack,
            Err(e) => {
                GeyserImpl::instance()
                    .logger()
                    .error(&format!("Could not load Geyser integrated resource pack: {}", e));
                PACK_ENABLED.store(false, Ordering::Relaxed);
                return;
            }
        };
        // Access version via the trait implementation on Header
        let header = &integrated.manifest().header;
        INTEGRATED_PACK_VERSION.get_or_init(|| {
            Arc::new(geyserite_api::pack::ResourcePackHeader::version(header).clone())
        });

        // Register the pack
        let low_priority = PriorityOption::new(PriorityOption::LOW).unwrap();
        match event.register(&integrated, Some(&[&low_priority])) {
            Ok(_) => {
                PACK_ENABLED.store(true, Ordering::Relaxed);
            }
            Err(e) => {
                GeyserImpl::instance()
                    .logger()
                    .error(&format!("Could not register GeyserIntegratedPack: {:?}", e));
                PACK_ENABLED.store(false, Ordering::Relaxed);
            }
        }
    }

    /// Pre-processes a resource pack about to be registered
    ///
    /// # Arguments
    /// * `pack` - The pack to check
    ///
    /// # Errors
    /// Returns an error if a duplicate was discovered
    fn pre_process_pack(pack: &GeyserResourcePack) -> Result<(), ResourcePackException> {
        if !PACK_ENABLED.load(Ordering::Relaxed) {
            return Ok(());
        }

        if pack.uuid() == INTEGRATED_PACK_UUID {
            Self::handle_duplicate_integrated_pack(pack)?;
            return Ok(());
        }

        if pack.uuid() == OPTIONAL_PACK_UUID {
            Self::handle_optional_pack(pack);
        }

        Ok(())
    }

    /// Handles duplicate integrated pack registration
    fn handle_duplicate_integrated_pack(duplicate: &dyn ResourcePack) -> Result<(), ResourcePackException> {
        let version = duplicate.manifest().header().version();

        if duplicate.codec().is_url_codec() {
            if let Some(integrated_version) = INTEGRATED_PACK_VERSION.get() {
                if *version == **integrated_version {
                    GeyserImpl::instance()
                        .logger()
                        .debug(&format!(
                            "Found GeyserIntegratedPack sent via UrlPackCodec (version: {})!",
                            version
                        ));
                } else {
                    GeyserImpl::instance()
                        .logger()
                        .warning(&format!(
                            "Found GeyserIntegratedPack sent via UrlPackCodec, but the version differs! \
                            (found: {}, expected: {}). Skipping our own, but things may not work as expected!",
                            version, integrated_version
                        ));
                }
            }
            // unregister_integrated_pack will be called by the implementer
            PACK_ENABLED.store(true, Ordering::Relaxed);
            return Ok(());
        }

        Err(ResourcePackException::from_cause(ResourcePackExceptionCause::Duplicate))
    }

    /// Handles optional pack detection
    fn handle_optional_pack(pack: &dyn ResourcePack) {
        if pack.codec().is_url_codec() {
            GeyserImpl::instance()
                .logger()
                .warning(
                    "Detected GeyserOptionalPack sent via the UrlPackCodec! Please migrate to sending the \
                    GeyserIntegratedPack instead - it will be required in the future for advanced features to work correctly!"
                );
        } else {
            GeyserImpl::instance()
                .logger()
                .warning(&format!(
                    "Detected GeyserOptionalPack! It should be removed {}, as Geyser now includes an improved version of this resource pack by default!",
                    Self::warn_message_location(pack.codec())
                ));
        }

        GeyserImpl::instance()
            .logger()
            .warning("Disabling the integrated pack...");
        // unregister_integrated_pack will be called by the implementer
        PACK_ENABLED.store(false, Ordering::Relaxed);
    }

    /// Generates warning message with pack location
    fn warn_message_location(codec: &dyn PackCodec) -> String {
        if let Some(path_codec) = codec.as_path_codec() {
            if let Ok(relative) = GeyserImpl::instance()
                .bootstrap()
                .config_folder()
                .join("packs")
                .strip_prefix(GeyserImpl::instance().bootstrap().config_folder())
            {
                return format!("(found in: {})", relative.display());
            }
            return format!("(found in: {})", path_codec.path().display());
        }
        "(registered with unknown codec)".to_string()
    }

    /// Unregisters the integrated pack
    fn unregister_integrated_pack(&mut self);

    /// Checks if the integrated pack is registered
    fn integrated_pack_registered(&self) -> bool;

    /// Checks if the integrated pack is active
    fn is_integrated_pack_active(&self) -> bool {
        GeyserImpl::instance()
            .config()
            .gameplay()
            .enable_integrated_pack()
            && self.integrated_pack_registered()
    }
}
