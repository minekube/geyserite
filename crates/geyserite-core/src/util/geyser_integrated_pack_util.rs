//! The resource pack that comes with Geyser
//!
//! Ported from: org/geysermc/geyser/util/GeyserIntegratedPackUtil.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/GeyserIntegratedPackUtil.java

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use geyserite_api::pack::{PackCodec, ResourcePackException, ResourcePackExceptionCause};
use parking_lot::Mutex;
use uuid::Uuid;

use crate::geyser::Geyser;
use crate::pack::geyser_resource_pack_manifest::Version;
use crate::pack::GeyserResourcePack;
use crate::registry::loader::ResourcePackLoader;
use crate::GeyserImpl;

/// The older pack that players or servers had to add on their own
pub const OPTIONAL_PACK_UUID: Uuid = Uuid::from_u128(0xe5f5c938_a701_11eb_b2a3_047d7bb283ba);

pub const INTEGRATED_PACK_UUID: Uuid = Uuid::from_u128(0x2254393d_8430_45b0_838a_bd397828c765);

const FILE_NAME: &str = "GeyserIntegratedPack.mcpack";

static VERSION: Mutex<Option<Version>> = Mutex::new(None);

/// Whether our pack is used at all
static ENABLED: AtomicBool = AtomicBool::new(true);

/// Reads our pack, unless the config turned it off
///
/// Ported from: `GeyserIntegratedPackUtil.registerGeyserPack`
pub fn load(config_folder: &Path) -> Option<GeyserResourcePack> {
    let enabled = Geyser::current_config().gameplay.enable_integrated_pack;
    ENABLED.store(enabled, Ordering::Relaxed);
    if !enabled {
        return None;
    }
    let cache = config_folder.join("cache");
    let path = cache.join(FILE_NAME);
    let pack = GeyserImpl::instance()
        .bootstrap()
        .get_resource(FILE_NAME)
        .and_then(|pack| {
            fs::create_dir_all(&cache).and_then(|()| fs::write(&path, pack)).map_err(|error| error.to_string())
        })
        .and_then(|()| ResourcePackLoader::read_pack(&path));
    match pack {
        Ok(pack) => {
            *VERSION.lock() = Some(pack.manifest().header.version);
            Some(pack)
        }
        Err(error) => {
            tracing::error!("Could not copy over Geyser integrated resource pack! {error}");
            ENABLED.store(false, Ordering::Relaxed);
            None
        }
    }
}

/// Whether our pack has to go because of a pack that is about to be added
///
/// Ported from: `GeyserIntegratedPackUtil.preProcessPack`
pub fn is_replaced_by(pack: &GeyserResourcePack) -> Result<bool, ResourcePackException> {
    if !ENABLED.load(Ordering::Relaxed) {
        return Ok(false);
    }
    let from_url = pack.codec().is_url_codec();
    if pack.uuid() == INTEGRATED_PACK_UUID {
        if !from_url {
            return Err(ResourcePackException::from_cause(ResourcePackExceptionCause::Duplicate));
        }
        let (version, ours) = (pack.manifest().header.version, *VERSION.lock());
        if Some(version) == ours {
            tracing::debug!("Found GeyserIntegratedPack sent via UrlPackCodec (version: {version})!");
        } else {
            tracing::warn!(
                "Found GeyserIntegratedPack sent via UrlPackCodec, but the version differs! (found: {version}, \
                 expected: {}). Skipping our own, but things may not work as expected!",
                ours.unwrap_or_default()
            );
        }
        return Ok(true);
    }
    if pack.uuid() == OPTIONAL_PACK_UUID {
        // Both at once would cause trouble
        if from_url {
            tracing::warn!(
                "Detected GeyserOptionalPack sent via the UrlPackCodec! Please migrate to sending the \
                 GeyserIntegratedPack instead - it will be required in the future for advanced features to work correctly!"
            );
        } else {
            tracing::warn!(
                "Detected GeyserOptionalPack! It should be removed {}, as Geyser now includes an improved version of \
                 this resource pack by default!",
                location(pack.codec().as_ref())
            );
        }
        tracing::warn!("Disabling the integrated pack...");
        ENABLED.store(false, Ordering::Relaxed);
        return Ok(true);
    }
    Ok(false)
}

fn location(codec: &dyn PackCodec) -> String {
    let Some(codec) = codec.as_path_codec() else { return "(registered by an extension)".to_owned() };
    let config_folder = GeyserImpl::instance().bootstrap().config_folder();
    let path = codec.path();
    format!("(found in: {})", path.strip_prefix(config_folder).unwrap_or(path).display())
}
