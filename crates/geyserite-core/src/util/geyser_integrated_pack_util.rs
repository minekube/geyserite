//! Utility for managing the Geyser integrated resource pack
//!
//! Ported from: org/geysermc/geyser/util/GeyserIntegratedPackUtil.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/GeyserIntegratedPackUtil.java

use std::sync::atomic::{AtomicBool, Ordering};

use geyserite_api::pack::{
    PackCodec, ResourcePack, ResourcePackException, ResourcePackExceptionCause, ResourcePackHeader,
    ResourcePackManifestVersion,
};
use parking_lot::RwLock;
use uuid::Uuid;

use crate::pack::GeyserResourcePack;
use crate::registry::loader::ResourcePackLoader;
use crate::GeyserImpl;

/// UUID for the optional pack (deprecated)
pub const OPTIONAL_PACK_UUID: Uuid = Uuid::from_u128(0xe5f5c938_a701_11eb_b2a3_047d7bb283ba);

/// UUID for the integrated pack
pub const INTEGRATED_PACK_UUID: Uuid = Uuid::from_u128(0x2254393d_8430_45b0_838a_bd397828c765);

/// Shared integrated pack version
static INTEGRATED_PACK_VERSION: RwLock<Option<ResourcePackManifestVersion>> = RwLock::new(None);

/// Whether the pack is enabled
static PACK_ENABLED: AtomicBool = AtomicBool::new(false);

/// Registers the pack that comes with Geyser, and steps back for one from elsewhere.
pub trait GeyserIntegratedPackUtil {
    fn register_geyser_pack(&mut self) {
        PACK_ENABLED.store(false, Ordering::Relaxed);
        if !GeyserImpl::instance().config().gameplay.enable_integrated_pack {
            return;
        }
        let integrated = match copy_and_read() {
            Ok(integrated) => integrated,
            Err(error) => {
                tracing::error!("Could not copy over Geyser integrated resource pack! {error}");
                return;
            }
        };
        *INTEGRATED_PACK_VERSION.write() = Some(ResourcePackHeader::version(&integrated.manifest().header).clone());
        match self.put_integrated_pack(&integrated) {
            Ok(()) => PACK_ENABLED.store(true, Ordering::Relaxed),
            Err(error) => tracing::error!("Could not register GeyserIntegratedPack! {error:?}"),
        }
    }

    /// Looks at a pack that is about to be registered. Fails for a second integrated one.
    fn pre_process_pack(&mut self, pack: &GeyserResourcePack) -> Result<(), ResourcePackException> {
        if !PACK_ENABLED.load(Ordering::Relaxed) {
            return Ok(());
        }
        match pack.uuid() {
            INTEGRATED_PACK_UUID => self.handle_duplicate_integrated_pack(pack),
            OPTIONAL_PACK_UUID => {
                self.handle_optional_pack(pack);
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn handle_duplicate_integrated_pack(&mut self, duplicate: &GeyserResourcePack) -> Result<(), ResourcePackException> {
        if !duplicate.codec().is_url_codec() {
            return Err(ResourcePackException::from_cause(ResourcePackExceptionCause::Duplicate));
        }
        let version = ResourcePackHeader::version(&duplicate.manifest().header);
        match &*INTEGRATED_PACK_VERSION.read() {
            Some(expected) if expected != version => tracing::warn!(
                "Found GeyserIntegratedPack sent via UrlPackCodec, but the version differs! (found: {version}, expected: \
                 {expected}). Skipping our own, but things may not work as expected!"
            ),
            _ => tracing::debug!("Found GeyserIntegratedPack sent via UrlPackCodec (version: {version})!"),
        }
        self.unregister_integrated_pack();
        Ok(())
    }

    fn handle_optional_pack(&mut self, pack: &GeyserResourcePack) {
        if pack.codec().is_url_codec() {
            tracing::warn!(
                "Detected GeyserOptionalPack sent via the UrlPackCodec! Please migrate to sending the GeyserIntegratedPack \
                 instead - it will be required in the future for advanced features to work correctly!"
            );
        } else {
            tracing::warn!(
                "Detected GeyserOptionalPack! It should be removed {}, as Geyser now includes an improved version of this \
                 resource pack by default!",
                location(&**pack.codec())
            );
        }
        tracing::warn!("Disabling the integrated pack...");
        self.unregister_integrated_pack();
        PACK_ENABLED.store(false, Ordering::Relaxed);
    }

    /// Registers the integrated pack without looking for another one.
    fn put_integrated_pack(&mut self, pack: &GeyserResourcePack) -> Result<(), ResourcePackException>;

    fn unregister_integrated_pack(&mut self);

    fn integrated_pack_registered(&self) -> bool;

    fn is_integrated_pack_active(&self) -> bool {
        GeyserImpl::instance().config().gameplay.enable_integrated_pack && self.integrated_pack_registered()
    }
}

/// Clients download the pack from a file.
fn copy_and_read() -> Result<GeyserResourcePack, String> {
    let folder = GeyserImpl::instance().config_folder().join("cache");
    let file = folder.join("GeyserIntegratedPack.mcpack");
    let pack = crate::resources::read("GeyserIntegratedPack.mcpack").ok_or("It is not in this build")?;
    std::fs::create_dir_all(folder).and_then(|()| std::fs::write(&file, pack)).map_err(|error| error.to_string())?;
    ResourcePackLoader::read_pack(&file)
}

fn location(codec: &dyn PackCodec) -> String {
    match codec.as_path_codec() {
        Some(codec) => {
            let folder = GeyserImpl::instance().config_folder();
            format!("(found in: {})", codec.path().strip_prefix(folder).unwrap_or(codec.path()).display())
        }
        None => "(registered with unknown codec)".to_owned(),
    }
}
