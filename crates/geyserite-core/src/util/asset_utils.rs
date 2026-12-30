//! Downloads the translations of the Java client from Mojang
//!
//! Ported from: org/geysermc/geyser/util/AssetUtils.java and the downloads in
//! org/geysermc/geyser/text/MinecraftLocale.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/AssetUtils.java

use std::collections::HashMap;
use std::future::Future;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, OnceLock, Weak};
use std::time::Duration;

use geyserite_protocol_java::minecraft_codec::MINECRAFT_VERSION;
use parking_lot::Mutex;
use serde::Deserialize;
use sha1::Sha1;
use tokio::sync::OnceCell;

use crate::text::{GeyserLocale, MinecraftLocale};
use crate::util::background::in_background;
use crate::util::file_utils::hash_of_file;
use crate::util::{remote_zip, WebUtils};

const VERSION_MANIFEST: &str = "https://launchermeta.mojang.com/mc/game/version_manifest.json";
const CLIENT_JAR_HASH_FILE: &str = "client_jar.hash";

/// For a language, which has about 500 KB
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(20);

/// Until Mojang is asked again after a failure, which doubles each time
const FIRST_RETRY: Duration = Duration::from_secs(5);
const LAST_RETRY: Duration = Duration::from_secs(10 * 60);

/// Hash of every language file Mojang offers for this Java version
static LOCALE_HASHES: OnceLock<HashMap<String, String>> = OnceLock::new();

#[derive(Deserialize)]
struct VersionManifest {
    versions: Vec<Version>,
}

#[derive(Deserialize)]
struct Version {
    id: String,
    url: String,
}

#[derive(Deserialize)]
struct VersionInfo {
    #[serde(rename = "assetIndex")]
    asset_index: Download,
    downloads: HashMap<String, Download>,
}

#[derive(Deserialize)]
struct Download {
    sha1: String,
    url: String,
}

#[derive(Deserialize)]
struct AssetIndex {
    objects: HashMap<String, Asset>,
}

#[derive(Deserialize)]
struct Asset {
    hash: String,
}

async fn get(url: &str) -> anyhow::Result<bytes::Bytes> {
    Ok(WebUtils::download_bytes(url).await?.into())
}

/// Learns which languages there are and makes sure that English, which every other language falls
/// back to, and the skins of players without one are there and up to date.
///
/// Ported from: `AssetUtils.generateAssetCache`, `MinecraftLocale.ensureEN_US`,
/// `MinecraftLocale.downloadDeprecations` and `AssetUtils.downloadAndRunClientJarTasks`
///
/// A decision that differs from Java, which only tries once: if Mojang doesn't answer at the start, all players
/// would see the keys instead of the texts until the next one.
pub async fn prepare_locales(config_folder: &Path) {
    until_it_works(|| try_to_prepare_locales(config_folder)).await;
}

/// Only the first failure is an error in the log, the others would say the same again and again.
async fn until_it_works<F: Future<Output = Result<(), String>>>(mut work: impl FnMut() -> F) {
    let Err(error) = work().await else { return };
    tracing::error!("{error}");
    let mut wait = FIRST_RETRY;
    loop {
        tokio::time::sleep(wait).await;
        let Err(error) = work().await else { return };
        tracing::debug!("{error}");
        wait = (wait * 2).min(LAST_RETRY);
    }
}

async fn try_to_prepare_locales(config_folder: &Path) -> Result<(), String> {
    let client = generate_asset_cache().await.map_err(|error| {
        let reason = format!("{error:#}");
        GeyserLocale::get_locale_string_log_args("geyser.locale.fail.asset_cache", &[&reason])
    })?;
    let loaded = run_client_jar_tasks(config_folder, &client).await;
    loaded.map_err(|error| format!("{} {error:#}", GeyserLocale::get_locale_string_log("geyser.locale.fail.en_us")))
}

/// Learns which languages there are, and where the client is.
async fn generate_asset_cache() -> anyhow::Result<Download> {
    let manifest: VersionManifest = serde_json::from_slice(&get(VERSION_MANIFEST).await?)?;
    let version = manifest
        .versions
        .iter()
        .find(|version| version.id == MINECRAFT_VERSION)
        .ok_or_else(|| anyhow::anyhow!(GeyserLocale::get_locale_string_log("geyser.locale.fail.latest_version")))?;
    let mut info: VersionInfo = serde_json::from_slice(&get(&version.url).await?)?;
    let index: AssetIndex = serde_json::from_slice(&get(&info.asset_index.url).await?)?;
    let hashes = index
        .objects
        .into_iter()
        .filter_map(|(name, asset)| {
            let locale = name.strip_prefix("minecraft/lang/")?.strip_suffix(".json")?;
            Some((locale.to_string(), asset.hash))
        })
        .collect();
    let _ = LOCALE_HASHES.set(hashes);

    info.downloads
        .remove("client")
        .ok_or_else(|| anyhow::anyhow!("Minecraft {MINECRAFT_VERSION} has no client download"))
}

/// English isn't among the assets, only inside the client.
async fn run_client_jar_tasks(config_folder: &Path, client: &Download) -> anyhow::Result<()> {
    let hash_file = config_folder.join("cache").join(CLIENT_JAR_HASH_FILE);
    let locales = ["en_us", "deprecated"].map(|name| {
        let path = MinecraftLocale::get_locale_path(config_folder, name);
        (format!("assets/minecraft/lang/{name}.json"), path)
    });
    let files: Vec<_> = locales.into_iter().chain(crate::skin::provided::files(config_folder)).collect();
    let (sha1, paths) = (client.sha1.clone(), files.iter().map(|(_, path)| path.clone()).collect::<Vec<_>>());
    let read_hash = hash_file.clone();
    let current = in_background(move || {
        std::fs::read_to_string(read_hash).is_ok_and(|hash| hash.trim() == sha1)
            && paths.iter().all(|path| path.exists())
    });
    if !current.await? {
        tracing::info!("{}", GeyserLocale::get_locale_string_log("geyser.locale.download.en_us"));
        let names: Vec<_> = files.iter().map(|(name, _)| name.as_str()).collect();
        let contents = remote_zip::read_files(&client.url, &names).await?;
        let sha1 = client.sha1.clone();
        // The hash comes last, as it tells that the others are there
        let files = files.into_iter().map(|(_, path)| path).zip(contents).chain([(hash_file, sha1.into_bytes())]);
        in_background(move || files.into_iter().try_for_each(|(path, content)| write(&path, &content))).await??;
        tracing::info!("{}", GeyserLocale::get_locale_string_log("geyser.locale.download.en_us.done"));
    }
    let config_folder = config_folder.to_owned();
    in_background(move || {
        crate::skin::provided::load(&config_folder);
        MinecraftLocale::ensure_en_us(&config_folder)
    })
    .await??;
    Ok(())
}

fn write(path: &Path, content: &[u8]) -> io::Result<()> {
    std::fs::create_dir_all(path.parent().expect("it is in a folder"))?;
    std::fs::write(path, content)
}

/// Work that is done once for everybody who needs its result at the same time. Whoever comes after it
/// ended starts it again.
#[derive(Default)]
struct Shared(Mutex<HashMap<String, Weak<OnceCell<()>>>>);

impl Shared {
    async fn run(&self, name: &str, work: impl Future<Output = ()>) {
        let cell = {
            let mut running = self.0.lock();
            running.retain(|_, cell| cell.strong_count() > 0);
            let cell = running.get(name).and_then(Weak::upgrade).unwrap_or_default();
            running.insert(name.to_string(), Arc::downgrade(&cell));
            cell
        };
        cell.get_or_init(|| work).await;
    }
}

/// Loads a language of a player, and downloads it first if it is missing or outdated. Players who join at
/// the same time with the same language wait for one of them to load it.
///
/// Ported from: `MinecraftLocale.downloadAndLoadLocale`
pub async fn download_and_load_locale(config_folder: &Path, locale: &str) {
    static LOADING: LazyLock<Shared> = LazyLock::new(Shared::default);
    // The Java edition calls Norwegian differently than Bedrock
    let java_locale = match locale.to_lowercase().as_str() {
        "nb_no" => "no_no".to_string(),
        other => other.to_string(),
    };
    let load = async {
        if MinecraftLocale::is_locale_loaded(locale) {
            return;
        }
        // Without a hash there was no internet at the start, but an earlier download may still be there
        let hash = LOCALE_HASHES.get().and_then(|hashes| hashes.get(&java_locale));
        if let Some(hash) = hash {
            let path = MinecraftLocale::get_locale_path(config_folder, &java_locale);
            if let Err(error) = download_locale(path, hash).await {
                tracing::error!("Unable to download locale file hash: {error:#}");
            }
        }
        let (folder, name) = (config_folder.to_owned(), java_locale.clone());
        let loaded = in_background(move || MinecraftLocale::load_locale_from_folder(&folder, &name)).await;
        match loaded.unwrap_or_else(|error| Err(error.into())) {
            Ok(true) => {}
            Ok(false) => {
                let is_known = hash.is_some() || java_locale == "en_us";
                let key = if is_known { "geyser.locale.fail.missing" } else { "geyser.locale.fail.invalid" };
                tracing::warn!("{}", GeyserLocale::get_locale_string_log_args(key, &[&java_locale]));
            }
            Err(error) => {
                let text = GeyserLocale::get_locale_string_log_args("geyser.locale.fail.json", &[&java_locale]);
                tracing::error!("{text}: {error}");
            }
        }
    };
    LOADING.run(&java_locale, load).await;
}

fn hash_of(path: &Path) -> io::Result<String> {
    Ok(hex(&hash_of_file::<Sha1>(path)?))
}

async fn download_locale(path: PathBuf, hash: &str) -> anyhow::Result<()> {
    let existing = path.clone();
    let current = in_background(move || hash_of(&existing)).await?.is_ok_and(|existing| existing == hash);
    if !current {
        let url = format!("https://resources.download.minecraft.net/{}/{hash}", &hash[..2]);
        // The player waits for it
        let content = tokio::time::timeout(DOWNLOAD_TIMEOUT, get(&url)).await??;
        in_background(move || std::fs::write(path, content)).await??;
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use serial_test::serial;

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_failed_start_is_tried_again() {
        let (start, tries) = (tokio::time::Instant::now(), Mutex::new(Vec::new()));
        let work = || async {
            let mut tries = tries.lock();
            tries.push(start.elapsed().as_secs());
            if tries.len() < 10 {
                Err("Mojang is away".to_owned())
            } else {
                Ok(())
            }
        };
        until_it_works(work).await;
        // Quickly at first, and every ten minutes in the end
        assert_eq!(*tries.lock(), [0, 5, 15, 35, 75, 155, 315, 635, 1235, 1835]);
    }

    #[tokio::test]
    #[serial]
    async fn a_language_that_is_already_there_needs_no_internet() {
        MinecraftLocale::unload("nb_NO");
        let directory = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(MinecraftLocale::get_locale_folder(directory.path())).unwrap();
        let path = MinecraftLocale::get_locale_path(directory.path(), "no_no");
        std::fs::write(path, r#"{"a": "Stein"}"#).unwrap();

        download_and_load_locale(directory.path(), "nb_NO").await;
        assert_eq!(MinecraftLocale::get_locale_string("a", "nb_NO"), "Stein");

        // Unknown languages stay in English
        download_and_load_locale(directory.path(), "xx_XX").await;
        assert!(!MinecraftLocale::is_locale_loaded("xx_XX"));
    }

    #[tokio::test(start_paused = true)]
    async fn a_server_that_says_nothing_is_not_waited_for_forever() {
        let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", silent.local_addr().unwrap());
        let answer = tokio::time::timeout(Duration::from_secs(600), get(&url)).await;
        assert!(answer.expect("it still waits").is_err());
    }

    #[tokio::test]
    async fn only_players_with_the_same_language_wait_for_each_other() {
        let (loading, go_on, loaded) = (Shared::default(), tokio::sync::Notify::new(), AtomicUsize::new(0));
        let load = |name: &'static str| {
            let (go_on, loaded) = (&go_on, &loaded);
            loading.run(name, async move {
                if name == "slow" {
                    go_on.notified().await;
                }
                loaded.fetch_add(1, Ordering::Relaxed);
            })
        };
        let others = async {
            load("fast").await;
            assert_eq!(loaded.load(Ordering::Relaxed), 1);
            go_on.notify_one();
        };
        tokio::join!(load("slow"), load("slow"), load("slow"), others);
        assert_eq!(loaded.load(Ordering::Relaxed), 2);
        // Nothing is kept, so if it failed the next player tries again
        go_on.notify_one();
        load("slow").await;
        assert_eq!(loaded.load(Ordering::Relaxed), 3);
    }
}
