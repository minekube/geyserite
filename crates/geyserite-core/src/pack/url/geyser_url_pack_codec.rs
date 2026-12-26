//! A resource pack that clients download from a URL
//!
//! Ported from: org/geysermc/geyser/pack/url/GeyserUrlPackCodec.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/pack/url/GeyserUrlPackCodec.java

use std::io;
use std::sync::Arc;

use geyserite_api::pack::{PackCodec, PathPackCodec, ReadSeek, UrlPackCodec};

use crate::pack::path::GeyserPathPackCodec;
use crate::pack::{GeyserResourcePack, ResourcePackHolder};
use crate::registry::loader::ResourcePackLoader;
use crate::registry::Registries;
use crate::text::GeyserLocale;
use crate::util::background::in_background;

/// Clients that can't reach the URL get the copy that Geyserite downloaded
#[derive(Clone)]
pub struct GeyserUrlPackCodec {
    url: String,
    fallback: Option<GeyserPathPackCodec>,
}

impl GeyserUrlPackCodec {
    pub fn new(url: String) -> Self {
        Self { url, fallback: None }
    }

    /// Downloads the pack, if that didn't happen yet
    pub async fn create(mut self) -> Result<GeyserResourcePack, String> {
        if self.fallback.is_none() {
            self.fallback = Some(ResourcePackLoader::download_pack(&self.url, false).await?);
        }
        ResourcePackLoader::read_url_pack(self)
    }

    /// The downloaded pack. Only packs that `create` returned are known to clients.
    pub fn fallback(&self) -> &GeyserPathPackCodec {
        self.fallback.as_ref().expect("the pack was not downloaded yet")
    }
}

/// Looks whether the pack at the URL is another one now, after a client was unable to download it
pub async fn test_for_changes(url: String, holder: ResourcePackHolder) {
    if let Err(error) = update(&url, &holder).await {
        tracing::error!("{} {error}", GeyserLocale::get_locale_string_log_args("geyser.resource_pack.broken", &[&url]));
        Registries::resource_packs().remove(&holder.uuid());
    }
}

async fn update(url: &str, holder: &ResourcePackHolder) -> Result<(), String> {
    let fallback = ResourcePackLoader::download_pack(url, true).await?;
    let path = fallback.path().to_owned();
    let pack = in_background(move || ResourcePackLoader::read_pack(&path)).await.map_err(|error| error.to_string())??;
    let pack = pack.with_content_key(holder.pack().content_key().to_owned());
    if pack.uuid() == holder.uuid() {
        let (old, new) = (holder.version(), pack.manifest().header.version);
        if *old == new {
            tracing::info!("No version or pack change detected: Was the resource pack server down?");
            return Ok(());
        }
        tracing::info!("Detected a new resource pack version ({new}, old version {old}) for pack at {url}!");
    } else {
        tracing::info!("Detected a new resource pack at the url {url}!");
        Registries::resource_packs().remove(&holder.uuid());
    }

    let codec = GeyserUrlPackCodec { url: url.to_owned(), fallback: Some(fallback) };
    let holder = holder.clone().with_pack(pack.with_codec(Arc::new(codec)));
    Registries::resource_packs().insert(holder.uuid(), holder);
    Ok(())
}

impl PackCodec for GeyserUrlPackCodec {
    fn sha256(&self) -> Vec<u8> {
        self.fallback().sha256()
    }

    fn size(&self) -> u64 {
        self.fallback().size()
    }

    fn serialize(&self) -> io::Result<Box<dyn ReadSeek>> {
        PackCodec::serialize(self.fallback())
    }

    fn is_url_codec(&self) -> bool {
        true
    }

    fn url(&self) -> Option<&str> {
        Some(&self.url)
    }
}

impl UrlPackCodec for GeyserUrlPackCodec {
    fn url(&self) -> &str {
        &self.url
    }
}
