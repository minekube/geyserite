//! A resource pack that clients download from a URL
//!
//! Ported from: org/geysermc/geyser/pack/url/GeyserUrlPackCodec.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/pack/url/GeyserUrlPackCodec.java

use std::io;
use std::sync::Arc;

use geyserite_api::pack::{PackCodec, ReadSeek, UrlPackCodec};

use super::RemotePack;
use crate::pack::path::GeyserPathPackCodec;
use crate::pack::{GeyserResourcePack, ResourcePackHolder};
use crate::registry::loader::ResourcePackLoader;
use crate::registry::{Registries, ResourcePackRegistry};
use crate::text::GeyserLocale;
use crate::util::background::in_background;

/// Clients that can't reach the URL get the copy that Geyserite downloaded
#[derive(Clone)]
pub struct GeyserUrlPackCodec {
    url: String,
    fallback: Option<Arc<RemotePack>>,
}

impl GeyserUrlPackCodec {
    pub fn new(url: String) -> Self {
        Self { url, fallback: None }
    }

    /// Downloads the pack, if that didn't happen yet
    pub async fn create(mut self) -> Result<GeyserResourcePack, String> {
        if self.fallback.is_none() {
            self.fallback = Some(ResourcePackLoader::download_pack(&self.url, false).await?.use_from_now_on()?);
        }
        ResourcePackLoader::read_url_pack(self)
    }

    /// The downloaded pack. Only packs that `create` returned are known to clients.
    pub fn fallback(&self) -> &GeyserPathPackCodec {
        self.fallback.as_ref().expect("the pack was not downloaded yet").codec()
    }
}

/// Looks whether the pack at the URL is another one now, after a client was unable to download it
pub async fn test_for_changes(url: String, holder: Arc<ResourcePackHolder>) {
    let registry = Registries::resource_packs();
    let updated = match ResourcePackLoader::download_pack(&url, true).await {
        Ok(download) => update(registry, &url, download, &holder).await,
        Err(error) => Err(error),
    };
    if let Err(error) = updated {
        tracing::error!("{} {error}", GeyserLocale::get_locale_string_log_args("geyser.resource_pack.broken", &[&url]));
        registry.remove(&holder.uuid());
    }
}

/// The download is deleted if it isn't used
async fn update(
    registry: &ResourcePackRegistry,
    url: &str,
    fallback: RemotePack,
    holder: &ResourcePackHolder,
) -> Result<(), String> {
    let path = fallback.path().to_owned();
    let pack =
        in_background(move || ResourcePackLoader::read_pack(&path)).await.map_err(|error| error.to_string())??;
    let pack = pack.with_content_key(holder.pack().content_key().to_owned());
    let is_same_pack = pack.uuid() == holder.uuid();
    if is_same_pack {
        let (old, new) = (holder.version(), pack.manifest().header.version);
        if *old == new {
            tracing::info!("No version or pack change detected: Was the resource pack server down?");
            return Ok(());
        }
        tracing::info!("Detected a new resource pack version ({new}, old version {old}) for pack at {url}!");
    } else {
        tracing::info!("Detected a new resource pack at the url {url}!");
    }

    let fallback = fallback.use_from_now_on()?;
    if !is_same_pack {
        registry.remove(&holder.uuid());
    }
    let codec = GeyserUrlPackCodec { url: url.to_owned(), fallback: Some(fallback) };
    let holder = holder.clone().with_pack(pack.with_codec(Arc::new(codec)));
    registry.insert(holder);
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

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Write};
    use std::path::Path;
    use std::time::Duration;

    use parking_lot::Mutex;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use uuid::Uuid;
    use zip::write::SimpleFileOptions;

    use super::*;
    use crate::util::WebUtils;

    fn zip(name: &str, content: &[u8]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(content).unwrap();
        zip.finish().unwrap().into_inner()
    }

    fn pack(uuid: Uuid, version: u32) -> Vec<u8> {
        let manifest = format!(r#"{{"header": {{"uuid": "{uuid}", "version": [{version}, 0, 0]}}}}"#);
        zip("manifest.json", manifest.as_bytes())
    }

    /// A web server with one pack, whose ETag is its size. Returns its URL.
    async fn serve(pack: Arc<Mutex<(Vec<u8>, usize)>>) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/pack.zip", listener.local_addr().unwrap());
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    request.push(stream.read_u8().await.unwrap());
                }
                let (content, size) = pack.lock().clone();
                let head = format!(
                    "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: application/zip\r\nETag: {size}\r\nContent-Length: {size}\r\n\r\n"
                );
                stream.write_all(head.as_bytes()).await.unwrap();
                // Who uses the one in the cache doesn't read it
                let _ = stream.write_all(&content).await;
            }
        });
        url
    }

    /// The packs in the folder, without the metadata
    fn files(folder: &Path) -> Vec<String> {
        let names = std::fs::read_dir(folder).unwrap().map(|file| file.unwrap().file_name().into_string().unwrap());
        let mut names: Vec<_> = names.filter(|name| !name.ends_with(".metadata")).collect();
        names.sort_unstable();
        names
    }

    fn file(holder: &ResourcePackHolder, folder: &Path) -> String {
        let is_of = |file: &String| {
            let mut content = Vec::new();
            holder.codec().serialize().unwrap().read_to_end(&mut content).unwrap();
            content == std::fs::read(folder.join(file)).unwrap()
        };
        files(folder).into_iter().find(is_of).unwrap()
    }

    #[tokio::test]
    async fn only_packs_that_are_in_use_stay_on_the_disk() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path();
        let (id, other) = (Uuid::from_u128(0x5e1f_0001), Uuid::from_u128(0x5e1f_0002));
        let served = Arc::new(Mutex::new((Vec::new(), 0)));
        let offer = |content: Vec<u8>| *served.lock() = (content.clone(), content.len());
        let url = serve(served.clone()).await;
        // Not that of the other tests, which would offer these packs
        let registry = &ResourcePackRegistry::new();
        let registered = |uuid| registry.get().get(&uuid).cloned();
        let download = |force| {
            let url = url.clone();
            async move {
                // The names have the time in them
                tokio::time::sleep(Duration::from_millis(2)).await;
                WebUtils::download_remote_pack_to(folder.to_owned(), &url, force).await
            }
        };
        let change = |holder: Arc<ResourcePackHolder>| {
            let (url, download) = (url.clone(), download(true));
            async move { update(registry, &url, download.await?, &holder).await }
        };

        // The start
        offer(pack(id, 1));
        let first = download(false).await.unwrap().use_from_now_on().unwrap();
        let first = GeyserUrlPackCodec { url: url.clone(), fallback: Some(first) }.create().await.unwrap();
        registry.insert(ResourcePackHolder::of(first));
        // The one that a player was offered
        let first = registered(id).unwrap();
        let first_file = files(folder);
        assert_eq!(first_file.len(), 1);
        // The URL is in the configuration twice, and the second pack isn't registered
        drop(download(false).await.unwrap().use_from_now_on().unwrap());

        // The same version, although it is another file
        offer(zip("pack.zip", &pack(id, 1)));
        change(first.clone()).await.unwrap();
        assert_eq!(files(folder), first_file);
        // Without a manifest, no zip, and less than was promised
        for (content, missing) in
            [(zip("a", b""), 0), (b"no zip".to_vec(), 0), (zip("a.zip", b""), 0), (pack(id, 2), 1)]
        {
            let size = content.len() + missing;
            *served.lock() = (content, size);
            change(first.clone()).await.unwrap_err();
            assert_eq!(files(folder), first_file);
        }
        // The next start still finds the one that is used, and it stays when that is over
        offer(pack(id, 1));
        drop(download(false).await.unwrap());
        assert_eq!(files(folder), first_file);

        // The player has the old one as long as they are here
        offer(zip("pack.zip", &pack(id, 2)));
        change(first.clone()).await.unwrap();
        let second = file(&registered(id).unwrap(), folder);
        assert_eq!((file(&first, folder), files(folder).len()), (first_file[0].clone(), 2));
        drop(first);
        assert_eq!(files(folder), [second.as_str()]);

        // Another pack, and nobody has the last one
        offer(pack(other, 1));
        let second = registered(id).unwrap();
        change(second).await.unwrap();
        assert!(registered(id).is_none());
        assert_eq!(files(folder), [file(&registered(other).unwrap(), folder)]);
        // The next start uses it without a download
        let cached = download(false).await.unwrap();
        assert_eq!(files(folder), [cached.path().file_name().unwrap().to_str().unwrap()]);
    }
}
