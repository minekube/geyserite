//! Loads the resource packs that every client gets
//!
//! Ported from: org/geysermc/geyser/registry/loader/ResourcePackLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/loader/ResourcePackLoader.java

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[allow(deprecated)]
use geyserite_api::event::lifecycle::GeyserLoadResourcePacksEvent;
use geyserite_api::EventBus;
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use uuid::Uuid;
use zip::ZipArchive;

use crate::event::r#type::GeyserDefineResourcePacksEventImpl;
use crate::geyser::Geyser;
use crate::pack::path::GeyserPathPackCodec;
use crate::pack::skull_resource_pack_manager::create_resource_pack;
use crate::pack::url::{test_for_changes, GeyserUrlPackCodec};
use crate::pack::{GeyserResourcePack, GeyserResourcePackManifest, ResourcePackHolder};
use crate::privacy::runtime_detail;
use crate::registry::{BlockRegistries, Registries};
use crate::session::GeyserSession;
use crate::text::GeyserLocale;
use crate::util::WebUtils;

/// The URLs that a client was unable to download a pack from, and when. A client that can't
/// asks us for every piece of the pack, but one look at the URL is enough.
static FAILED_PACKS: Lazy<Mutex<HashMap<String, Instant>>> = Lazy::new(Mutex::default);

const FAILED_PACK_EXPIRATION: Duration = Duration::from_secs(15 * 60);

/// Some Bedrock platforms can't open files with longer paths
const MAX_PATH_LENGTH: usize = 80;

pub struct ResourcePackLoader;

impl ResourcePackLoader {
    fn is_pack_file(path: &Path) -> bool {
        path.extension().is_some_and(|extension| extension == "zip" || extension == "mcpack")
    }

    /// Reads the packs in the `packs` folder and from the URLs in the config, and lets extensions
    /// change what is sent to clients
    #[allow(deprecated)]
    pub async fn load(geyser: &Geyser) -> HashMap<Uuid, ResourcePackHolder> {
        let config_folder = geyser.config_folder();
        let mut paths = pack_files(&config_folder.join("packs"));
        paths.extend(create_resource_pack(config_folder, &BlockRegistries::sorted_custom_skulls()));

        let mut event = GeyserLoadResourcePacksEvent::new(paths);
        geyser.event_bus().fire(&mut event);

        let mut packs = GeyserDefineResourcePacksEventImpl::new(config_folder);
        for path in event.resource_packs() {
            let registered = Self::read_pack(path)
                .and_then(|pack| packs.register(&pack, Vec::new()).map_err(|error| error.to_string()));
            if let Err(error) = registered {
                log_broken(&path.display().to_string(), &error);
            }
        }

        for url in &geyser.config().advanced.resource_pack_urls {
            let registered = GeyserUrlPackCodec::new(url.clone())
                .create()
                .await
                .and_then(|pack| packs.register(&pack, Vec::new()).map_err(|error| error.to_string()));
            if let Err(error) = registered {
                log_broken(url, &error);
            }
        }
        geyser.event_bus().fire(&mut packs);

        // The ones in use were just touched
        cleanup_remote_packs(&config_folder.join("cache").join("remote_packs"));
        packs.into_packs()
    }

    /// Reads a pack. The key of an encrypted one is in a file next to it, for example
    /// `test.zip.key` for `test.zip`.
    pub fn read_pack(path: &Path) -> Result<GeyserResourcePack, String> {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if !Self::is_pack_file(path) {
            return Err(format!("Resource pack {name} must be a .zip or .mcpack file!"));
        }
        let manifest = read_manifest(path, &name)?;

        let key_file = path.with_file_name(format!("{name}.key"));
        let content_key = if key_file.exists() {
            fs::read_to_string(key_file).unwrap_or_else(|error| {
                tracing::error!("Failed to read content key for resource pack {name}: {error}");
                String::new()
            })
        } else {
            String::new()
        };
        Ok(GeyserResourcePack::new(Arc::new(GeyserPathPackCodec::new(path.to_path_buf())), manifest, content_key))
    }

    /// Reads a pack that was downloaded
    pub fn read_url_pack(codec: GeyserUrlPackCodec) -> Result<GeyserResourcePack, String> {
        use geyserite_api::pack::{PathPackCodec, UrlPackCodec};
        let manifest = read_manifest(codec.fallback().path(), UrlPackCodec::url(&codec))?;
        Ok(GeyserResourcePack::new(Arc::new(codec), manifest, String::new()))
    }

    /// Called for each piece of a pack that a client asks us for, although it should have
    /// downloaded the pack from the URL
    pub fn test_remote_pack(session: &GeyserSession, url: &str, holder: &ResourcePackHolder) {
        {
            let mut failed = FAILED_PACKS.lock();
            failed.retain(|_, since| since.elapsed() < FAILED_PACK_EXPIRATION);
            if failed.contains_key(url) {
                return;
            }
            failed.insert(url.to_owned(), Instant::now());
        }
        let device = session.device_os().display_name();
        tracing::warn!(
            "Bedrock client ({}, playing on {device}) was not able to download the resource pack at {url}!",
            runtime_detail(&session.bedrock_username())
        );

        if !Registries::resource_packs().get().contains_key(&holder.uuid()) {
            tracing::warn!("Skipping remote resource pack check as pack is not present in global resource pack registry.");
            return;
        }
        tokio::spawn(test_for_changes(url.to_owned(), holder.clone()));
    }

    pub async fn download_pack(url: &str, force: bool) -> Result<GeyserPathPackCodec, String> {
        let path = WebUtils::download_remote_pack(url, force).await?;
        if !Self::is_pack_file(&path) {
            return Err(format!("Invalid pack format from url {url}! Not a .zip or .mcpack file."));
        }
        let pack = open(&path)?;
        if !pack.file_names().any(|name| name.contains("manifest.json")) {
            return Err(format!("The pack at the url {url} does not contain a manifest file!"));
        }
        if pack.file_names().any(|name| name == "manifest.json" || name == "pack_manifest.json") {
            tracing::debug!(
                "The remote resource pack from {url} contains a manifest.json file at the root of the zip file. \
                 This may not work for remote packs, and could cause Bedrock clients to fall back to request the pack \
                 from the server. Please put the pack file in a subfolder, and provide that zip in the URL."
            );
        }
        Ok(GeyserPathPackCodec::new(path))
    }

    pub fn clear() {
        Registries::resource_packs().clear();
        FAILED_PACKS.lock().clear();
    }
}

fn log_broken(pack: &str, error: &str) {
    tracing::error!("{} {error}", GeyserLocale::get_locale_string_log_args("geyser.resource_pack.broken", &[pack]));
}

fn pack_files(folder: &Path) -> Vec<PathBuf> {
    if !folder.exists() {
        if let Err(error) = fs::create_dir(folder) {
            tracing::error!("Could not create packs directory: {error}");
        }
    }
    match fs::read_dir(folder) {
        Ok(entries) => {
            entries.flatten().map(|entry| entry.path()).filter(|path| ResourcePackLoader::is_pack_file(path)).collect()
        }
        Err(error) => {
            tracing::error!("Could not list packs directory: {error}");
            Vec::new()
        }
    }
}

fn open(path: &Path) -> Result<ZipArchive<File>, String> {
    let file = File::open(path).map_err(|error| error.to_string())?;
    ZipArchive::new(file).map_err(|error| error.to_string())
}

/// Reads who the pack is. `location` is what the pack is called in the log.
fn read_manifest(path: &Path, location: &str) -> Result<GeyserResourcePackManifest, String> {
    let mut pack = open(path)?;
    let names: Vec<_> = pack.file_names().map(str::to_owned).collect();
    let mut manifest = None;
    for name in names {
        let length = name.encode_utf16().count();
        if length >= MAX_PATH_LENGTH {
            tracing::warn!(
                "The resource pack {location} has a file in it that meets or exceeds 80 characters in its path \
                 ({name}, {length} characters long). This will cause problems on some Bedrock platforms. Please \
                 rename it to be shorter, or reduce the amount of folders needed to get to the file."
            );
        }
        if name.contains("manifest.json") {
            let mut bytes = Vec::new();
            let mut file = pack.by_name(&name).map_err(|error| error.to_string())?;
            file.read_to_end(&mut bytes).map_err(|error| error.to_string())?;
            let found = GeyserResourcePackManifest::parse(&String::from_utf8_lossy(&bytes)).map_err(|error| error.to_string())?;
            if !found.header.uuid.is_nil() {
                manifest = Some(found);
            }
        }
    }
    manifest.ok_or_else(|| format!("{location} does not contain a valid pack_manifest.json or manifest.json"))
}

/// Deletes the downloads that weren't used at this start
fn cleanup_remote_packs(folder: &Path) {
    const UNUSED: Duration = Duration::from_secs(60 * 60);
    let Ok(entries) = fs::read_dir(folder) else { return };
    let unused = entries.flatten().filter(|entry| {
        let modified = entry.metadata().and_then(|metadata| metadata.modified());
        modified.is_ok_and(|modified| modified.elapsed().is_ok_and(|age| age > UNUSED))
    });
    let count = unused.filter(|entry| fs::remove_file(entry.path()).is_ok()).count();
    if count > 0 {
        tracing::debug!("Removed {count} cached resource pack files as they are no longer in use!");
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use geyserite_api::pack::option::PriorityOption;
    use geyserite_api::pack::ResourcePackOptionType;
    use zip::write::SimpleFileOptions;

    use super::*;
    use crate::pack::geyser_resource_pack_manifest::Version;

    /// Ported from: `ResourcePackLoaderTest.testPathMatcher`
    #[test]
    fn recognizes_packs() {
        for path in ["pack.mcpack", "pack.zip", "packs/category/pack.mcpack", "packs/Resource+Pack+1.2.3.zip"] {
            assert!(ResourcePackLoader::is_pack_file(Path::new(path)), "{path}");
        }
        for path in ["resource.pack", "pack.7zip", "packs"] {
            assert!(!ResourcePackLoader::is_pack_file(Path::new(path)), "{path}");
        }
    }

    fn write_pack(path: &Path, files: &[(&str, &str)]) {
        let mut zip = zip::ZipWriter::new(File::create(path).unwrap());
        for (name, content) in files {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(content.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }

    fn manifest(id: u128, version: u32) -> String {
        let id = Uuid::from_u128(id);
        format!(
            "\u{feff}{{ // a comment\n\"format_version\": 2, /* two */ \"header\": {{\"name\": \"https://x\", \
             \"uuid\": \"{id}\", \"version\": [{version}, 0, 0]}}}}"
        )
    }

    /// Ported from: `ResourcePackLoaderTest.testPack` and `testEncryptedPack`
    #[test]
    fn reads_packs_and_their_keys() {
        let folder = tempfile::tempdir().unwrap();
        let plain = folder.path().join("plain.mcpack");
        write_pack(&plain, &[("folder/manifest.json", &manifest(1, 1))]);
        let pack = ResourcePackLoader::read_pack(&plain).unwrap();
        assert_eq!(pack.uuid(), Uuid::from_u128(1));
        assert_eq!(pack.manifest().header.name, "https://x");
        assert_eq!(pack.content_key(), "");

        let encrypted = folder.path().join("encrypted.zip");
        write_pack(&encrypted, &[("manifest.json", &manifest(2, 1))]);
        fs::write(folder.path().join("encrypted.zip.key"), "JAGcSXcXwcODc1YS70GzeWAUKEO172UA").unwrap();
        let pack = ResourcePackLoader::read_pack(&encrypted).unwrap();
        assert_eq!(pack.content_key(), "JAGcSXcXwcODc1YS70GzeWAUKEO172UA");

        let empty = folder.path().join("empty.zip");
        write_pack(&empty, &[("texture.png", "")]);
        assert!(ResourcePackLoader::read_pack(&empty).is_err());
        assert_eq!(pack_files(folder.path()).len(), 3);
    }

    #[test]
    fn a_pack_of_a_server_replaces_ours() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("pack.zip");
        let mut event = GeyserDefineResourcePacksEventImpl::new(folder.path());
        let ours = crate::util::INTEGRATED_PACK_UUID;
        assert!(event.packs().contains_key(&ours));
        let priority = event.option(ours, ResourcePackOptionType::Priority).unwrap().unwrap();
        assert_eq!(priority.value_any().downcast_ref(), Some(&PriorityOption::LOW));

        // As a file it is just a duplicate
        write_pack(&path, &[("a/manifest.json", &manifest(ours.as_u128(), 1))]);
        let pack = ResourcePackLoader::read_pack(&path).unwrap();
        assert!(event.register(&pack, Vec::new()).is_err());
        assert!(event.packs()[&ours].codec().url().is_none());

        // GeyserOptionalPack is older and can't be used together with ours
        write_pack(&path, &[("a/manifest.json", &manifest(crate::util::OPTIONAL_PACK_UUID.as_u128(), 1))]);
        event.register(&ResourcePackLoader::read_pack(&path).unwrap(), Vec::new()).unwrap();
        assert!(!event.packs().contains_key(&ours));
        assert_eq!(event.packs().len(), 1);
    }

    /// What the class of Java does with these on Gson 2.10.1
    #[test]
    fn manifests_are_read_as_leniently_as_in_java() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("pack.zip");
        let read = |header: &str, rest: &str| {
            let uuid = "eebb4ea8-a701-11eb-95ba-047d7bb283ba";
            let manifest = format!("{{\"header\": {{\"uuid\": \"{uuid}\"{header}}}{rest}}}");
            write_pack(&path, &[("manifest.json", &manifest)]);
            read_manifest(&path, "pack.zip").map_err(|error| format!("{manifest}: {error}"))
        };

        for nothing in ["", r#", "name": null, "description": null, "version": null, "min_engine_version": null"#] {
            let header = read(nothing, r#", "modules": null"#).unwrap().header;
            assert_eq!((header.name.as_str(), header.description.as_str()), ("", ""));
            assert_eq!(header.version, Version::default());
        }
        for version in ["[1, 20, 0, 0]", "[1, 20, 0, \"x\"]", "[1, 20, 0,]", "[1, 20, 0, , ]", "[\"1\", \"20\", \"0\"]", "[1.0, 20.0, 0]", "\"1.20.0.4\""] {
            let read = read(&format!(", \"version\": {version}, \"min_engine_version\": {version}"), "").unwrap();
            assert_eq!(read.header.version, Version::new(1, 20, 0), "{version}");
            assert_eq!(read.header.minimum_supported_minecraft_version, Version::new(1, 20, 0), "{version}");
        }
        for version in ["\"2\"", "2.0", "\"2.0\"", "\" 2 \""] {
            assert_eq!(read("", &format!(", \"format_version\": {version}")).unwrap().format_version, 2, "{version}");
        }
        for modules in [r#"{"type": "resources", "uuid": null},"#, r#"{"type": "resources"}, /* last */ , "#, r#"null, {"type": "resources"}"#, r#", , {"type": "resources"}"#] {
            let read = read("", &format!(", \"modules\": [{modules}]")).unwrap();
            assert_eq!(read.modules.iter().map(|module| module.module_type.as_str()).collect::<Vec<_>>(), ["resources"]);
        }
        let subpacks = read("", r#", "subpacks": [{"folder_name": null, "name": 5, "memory_tier": "1"}, {"memory_tier": null}]"#);
        let subpacks = subpacks.unwrap().subpacks;
        assert_eq!((subpacks[0].name.as_str(), subpacks[0].memory_tier, subpacks[1].memory_tier), ("5", Some(1.0), None));
        // The last one counts, and a text may have line breaks and look like the end of a list
        let name = read(", \"name\": \"a\", \"name\": \"b\n,]\"", "").unwrap().header.name;
        assert_eq!(name, "b\n,]");

        // Java refuses these too
        for (header, rest) in [
            (", \"name\": \"a\",", ""),
            (", \"name\": []", ""),
            (", \"version\": {}", ""),
            (", \"version\": [1, null, 3]", ""),
            (", \"version\": [1, , 3]", ""),
            (", \"version\": [1, 20, ]", ""),
            (", \"name\": \"a\", , \"description\": \"b\"", ""),
            ("", ", \"modules\": {}"),
            ("", ", \"modules\": [{\"uuid\": \"no\"}]"),
            ("", ", \"format_version\": \"two\""),
            ("", ", \"format_version\": true"),
            ("", ", \"format_version\": 2.5"),
        ] {
            assert!(read(header, rest).is_err(), "{header}{rest}");
        }
    }
}
