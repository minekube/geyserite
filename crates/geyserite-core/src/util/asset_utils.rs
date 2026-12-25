//! Downloads the translations of the Java client from Mojang
//!
//! Ported from: org/geysermc/geyser/util/AssetUtils.java and the downloads in
//! org/geysermc/geyser/text/MinecraftLocale.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/AssetUtils.java

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use geyserite_protocol_java::minecraft_codec::MINECRAFT_VERSION;
use serde::Deserialize;
use sha1::{Digest, Sha1};

use crate::text::MinecraftLocale;
use crate::util::web_utils::WebUtils;

const VERSION_MANIFEST: &str = "https://launchermeta.mojang.com/mc/game/version_manifest.json";
const CLIENT_JAR_HASH_FILE: &str = "client_jar.hash";

/// Hash of every language file Mojang offers for this Java version, and where they are kept
struct Locales {
    config_folder: PathBuf,
    hashes: HashMap<String, String>,
}

static LOCALES: OnceLock<Locales> = OnceLock::new();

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
    Ok(reqwest::get(url).await?.error_for_status()?.bytes().await?)
}

/// Learns which languages there are and makes sure that English, which every other language falls
/// back to, and the skins of players without one are there and up to date.
///
/// Ported from: `AssetUtils.generateAssetCache`, `MinecraftLocale.ensureEN_US`,
/// `MinecraftLocale.downloadDeprecations` and `AssetUtils.downloadAndRunClientJarTasks`
pub async fn prepare_locales(config_folder: &Path) -> anyhow::Result<()> {
    let manifest: VersionManifest = serde_json::from_slice(&get(VERSION_MANIFEST).await?)?;
    let version = manifest
        .versions
        .iter()
        .find(|version| version.id == MINECRAFT_VERSION)
        .ok_or_else(|| anyhow::anyhow!("Mojang doesn't list Minecraft {MINECRAFT_VERSION}"))?;
    let info: VersionInfo = serde_json::from_slice(&get(&version.url).await?)?;
    let index: AssetIndex = serde_json::from_slice(&get(&info.asset_index.url).await?)?;
    let hashes = index
        .objects
        .into_iter()
        .filter_map(|(name, asset)| {
            let locale = name.strip_prefix("minecraft/lang/")?.strip_suffix(".json")?;
            Some((locale.to_string(), asset.hash))
        })
        .collect();
    let _ = LOCALES.set(Locales {
        config_folder: config_folder.to_path_buf(),
        hashes,
    });

    // English isn't among the assets, only inside the client
    let client = info
        .downloads
        .get("client")
        .ok_or_else(|| anyhow::anyhow!("Minecraft {MINECRAFT_VERSION} has no client download"))?;
    let hash_file = config_folder.join("cache").join(CLIENT_JAR_HASH_FILE);
    let locales = ["en_us", "deprecated"].map(|name| {
        let path = MinecraftLocale::get_locale_path(config_folder, name);
        (format!("assets/minecraft/lang/{name}.json"), path)
    });
    let deprecated = locales[1].1.clone();
    let files: Vec<_> =
        locales.into_iter().chain(crate::skin::provided::files(config_folder)).collect();
    let current = std::fs::read_to_string(&hash_file).is_ok_and(|hash| hash.trim() == client.sha1);
    if !current || files.iter().any(|(_, path)| !path.exists()) {
        tracing::info!("Downloading the English translations and default skins of Minecraft {MINECRAFT_VERSION}");
        let jar_file = config_folder.join("tmp_locale.jar");
        WebUtils::download_file(&client.url, &jar_file).await?;
        let mut jar = zip::ZipArchive::new(std::fs::File::open(&jar_file)?)?;
        for (name, path) in &files {
            let mut content = Vec::new();
            jar.by_name(name)?.read_to_end(&mut content)?;
            if let Some(folder) = path.parent() {
                std::fs::create_dir_all(folder)?;
            }
            std::fs::write(path, content)?;
        }
        std::fs::create_dir_all(config_folder.join("cache"))?;
        std::fs::write(hash_file, &client.sha1)?;
        drop(jar);
        std::fs::remove_file(jar_file)?;
    }
    crate::skin::provided::load(config_folder);
    MinecraftLocale::load_deprecations_from_path(&deprecated)?;
    MinecraftLocale::ensure_en_us(config_folder)?;
    Ok(())
}

/// Loads a language of a player, and downloads it first if it is missing or outdated.
///
/// Ported from: `MinecraftLocale.downloadAndLoadLocale`
pub async fn download_and_load_locale(locale: &str) -> anyhow::Result<()> {
    let Some(locales) = LOCALES.get() else { return Ok(()) };
    if MinecraftLocale::is_locale_loaded(locale) {
        return Ok(());
    }
    // Java calls it differently, https://minecraft.wiki/w/Language
    let locale = match locale.to_lowercase().as_str() {
        "nb_no" => "no_no".to_string(),
        other => other.to_string(),
    };
    let path = MinecraftLocale::get_locale_path(&locales.config_folder, &locale);
    if let Some(hash) = locales.hashes.get(&locale) {
        let current = std::fs::read(&path).is_ok_and(|file| hex(&Sha1::digest(file)) == *hash);
        if !current {
            let url = format!("https://resources.download.minecraft.net/{}/{hash}", &hash[..2]);
            std::fs::write(&path, get(&url).await?)?;
        }
    }
    if !MinecraftLocale::load_locale_from_folder(&locales.config_folder, &locale)? {
        tracing::warn!("Minecraft has no translations for {locale}");
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
