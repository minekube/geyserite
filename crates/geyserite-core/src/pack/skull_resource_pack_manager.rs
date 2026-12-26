//! The resource pack with the player heads that are custom blocks for Bedrock
//!
//! Ported from: org/geysermc/geyser/pack/SkullResourcePackManager.java

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use image::imageops::{crop_imm, replace};
use image::RgbaImage;
use sha2::{Digest, Sha256};
use uuid::Uuid;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use super::GeyserResourcePackManifest;
use crate::constants::MINECRAFT_SKIN_SERVER_URL;
use crate::registry::custom_types::CustomSkull;
use crate::skin::provider::request_image;
use crate::util::background::in_background;

const RESOURCE_PACK_VERSION: u64 = 8;
const MANIFEST: &str = "manifest.json";

/// The files that are the same in every pack
const BASE_FILES: [&str; 6] = [
    "animations/disable.animation.json",
    "animations/player_skull.animation.json",
    "models/blocks/player_skull.geo.json",
    "models/blocks/player_skull_hand.geo.json",
    "models/blocks/player_skull_wall.geo.json",
    "pack_icon.png",
];

fn resource(path: &str) -> String {
    crate::resources::text(&format!("bedrock/skull_resource_pack/{path}"))
}

fn skin_folder(config_folder: &Path) -> PathBuf {
    config_folder.join("cache").join("player_skulls")
}

fn skin_file(config_folder: &Path, skin_hash: &str) -> PathBuf {
    skin_folder(config_folder).join(format!("{skin_hash}.png"))
}

/// Creates the pack, or takes the last one if it has the same heads. There is none without heads.
///
/// Ported from: `SkullResourcePackManager.createResourcePack`
pub fn create_resource_pack(config_folder: &Path, skulls: &[Arc<CustomSkull>]) -> Option<PathBuf> {
    clean_skin_folder(config_folder, skulls);

    let pack = config_folder.join("cache").join("player_skulls.mcpack");
    if skulls.is_empty() {
        let _ = std::fs::remove_file(&pack);
        return None;
    }
    if has_same_heads(&pack, skulls) {
        tracing::info!("Reusing cached player skull resource pack.");
        return Some(pack);
    }
    tracing::info!("Creating skull resource pack.");
    if let Err(error) = write_pack(&pack, config_folder, skulls) {
        tracing::error!(
            "Unable to create player skull resource pack! Bedrock players will see dirt blocks \
             instead of custom skull blocks. {error}"
        );
        let _ = std::fs::remove_file(&pack);
        return None;
    }
    tracing::info!("Finished creating skull resource pack.");
    Some(pack)
}

/// Keeps the parts of a skin that belong to the head, for the pack.
///
/// Ported from: `SkullResourcePackManager.cacheSkullSkin`
pub async fn cache_skull_skin(config_folder: &Path, skin_hash: &str) -> Result<(), String> {
    let file = skin_file(config_folder, skin_hash);
    if file.exists() {
        return Ok(());
    }
    let skin = request_image(&format!("{MINECRAFT_SKIN_SERVER_URL}{skin_hash}"), false).await?;
    let folder = skin_folder(config_folder);
    let save = move || {
        std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        head_texture(&skin).save(file).map_err(|error| error.to_string())
    };
    in_background(save).await.map_err(|error| error.to_string())?
}

/// Only 48x16, which saves space and memory
fn head_texture(skin: &RgbaImage) -> RgbaImage {
    let mut head = RgbaImage::new(48, 16);
    let mut copy = |(x, y, width), to_x, to_y| {
        replace(&mut head, &*crop_imm(skin, x, y, width, 8), to_x, to_y);
    };
    // Right, front, left and back of the head and the hat
    copy((0, 8, 32), 0, 0);
    copy((32, 8, 32), 0, 8);
    // Top and bottom of the head and the hat
    copy((8, 0, 16), 32, 0);
    copy((40, 0, 16), 32, 8);
    head
}

/// Ported from: `SkullResourcePackManager.cleanSkullSkinCache`
fn clean_skin_folder(config_folder: &Path, skulls: &[Arc<CustomSkull>]) {
    let Ok(files) = std::fs::read_dir(skin_folder(config_folder)) else { return };
    for file in files.flatten() {
        let name = file.file_name();
        let is_used = |skull: &Arc<CustomSkull>| {
            name.to_str().and_then(|name| name.strip_suffix(".png")) == Some(&skull.skin_hash)
        };
        if !skulls.iter().any(is_used) {
            let _ = std::fs::remove_file(file.path());
        }
    }
}

fn write_pack(
    pack: &Path,
    config_folder: &Path,
    skulls: &[Arc<CustomSkull>],
) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(config_folder.join("cache"))?;
    let mut zip = ZipWriter::new(std::fs::File::create(pack)?);
    let mut add = |path: String, content: &[u8]| -> Result<(), Box<dyn std::error::Error>> {
        zip.start_file(format!("skull_resource_pack/{path}"), SimpleFileOptions::default())?;
        Ok(zip.write_all(content)?)
    };

    for path in BASE_FILES {
        let content = crate::resources::read(&format!("bedrock/skull_resource_pack/{path}"));
        add(path.to_string(), &content.ok_or_else(|| format!("there is no {path}"))?)?;
    }
    let [header, module] = pack_uuids(skulls).map(|uuid| uuid.to_string());
    let manifest =
        resource("manifest.json").replace("${uuid1}", &header).replace("${uuid2}", &module);
    add(MANIFEST.to_string(), manifest.as_bytes())?;
    let textures: Vec<_> = skulls.iter().map(|skull| texture_entry(&skull.skin_hash)).collect();
    let textures =
        resource("textures/terrain_texture.json").replace("${texture_data}", &textures.join(",\n"));
    add("textures/terrain_texture.json".to_string(), textures.as_bytes())?;

    // A quarter of the directions a head on the floor can look to, the blocks are rotated for the
    // others
    for (quadrant, rotation) in [("a", "0.0"), ("b", "22.5"), ("c", "45.0"), ("d", "67.5")] {
        let geometry = resource("models/blocks/player_skull_floor.geo.json")
            .replace("${quadrant}", quadrant)
            .replace("${y_rotation}", rotation);
        let path = format!("models/blocks/player_skull_floor_{quadrant}.geo.json");
        add(path, geometry.as_bytes())?;
    }

    for skull in skulls {
        let texture = truncate_hash(&skull.skin_hash);
        let skin = std::fs::read(skin_file(config_folder, &skull.skin_hash))?;
        add(format!("textures/blocks/{texture}.png"), &skin)?;
        let attachable = resource("attachables/template_attachable.json")
            .replace("${identifier}", skull.identifier())
            .replace("${texture}", texture);
        add(format!("attachables/{texture}.json"), attachable.as_bytes())?;
    }
    zip.finish()?;
    Ok(())
}

fn texture_entry(skin_hash: &str) -> String {
    let texture = truncate_hash(skin_hash);
    format!(
        "\"geyser.{skin_hash}_player_skin\":{{\"textures\":\"textures/blocks/{texture}\"}}"
    )
}

/// Bedrock doesn't download a pack again that it has with the same UUIDs, so they depend on the
/// heads.
///
/// Ported from: `SkullResourcePackManager.generatePackUUIDs`
fn pack_uuids(skulls: &[Arc<CustomSkull>]) -> [Uuid; 2] {
    let mut hashes: Vec<_> = skulls.iter().map(|skull| skull.skin_hash.as_str()).collect();
    hashes.sort_unstable();
    let mut digest = Sha256::new();
    digest.update(RESOURCE_PACK_VERSION.to_le_bytes());
    for hash in hashes {
        digest.update(hash);
    }
    let digest: [u8; 32] = digest.finalize().into();
    [0, 16].map(|start| Uuid::from_slice(&digest[start..start + 16]).expect("it's 16 bytes"))
}

/// Ported from: `SkullResourcePackManager.canReusePack`
fn has_same_heads(pack: &Path, skulls: &[Arc<CustomSkull>]) -> bool {
    let Some(manifest) = read_manifest(pack) else { return false };
    let [header, module] = pack_uuids(skulls);
    let resources = manifest.modules.iter().find(|module| module.module_type == "resources");
    manifest.header.uuid == header && resources.is_some_and(|it| it.uuid == module)
}

fn read_manifest(pack: &Path) -> Option<GeyserResourcePackManifest> {
    let mut zip = ZipArchive::new(std::fs::File::open(pack).ok()?).ok()?;
    let mut manifest = String::new();
    let mut file = zip.by_name(&format!("skull_resource_pack/{MANIFEST}")).ok()?;
    file.read_to_string(&mut manifest).ok()?;
    serde_json::from_str(&manifest).ok()
}

/// Paths in packs can't be long
fn truncate_hash(hash: &str) -> &str {
    hash.char_indices().nth(32).map_or(hash, |(end, _)| &hash[..end])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::loader::ResourcePackLoader;
    use crate::skin::web::testing::{answer, png, requests};

    const HASH: &str = "a90790c57e181ed13aded14c47ee2f7c8de3533e017ba957af7bdf9df1bde94f";

    fn file_in(pack: &Path, path: &str) -> Vec<u8> {
        let mut zip = ZipArchive::new(std::fs::File::open(pack).unwrap()).unwrap();
        let mut content = Vec::new();
        let mut file = zip.by_name(&format!("skull_resource_pack/{path}")).expect(path);
        file.read_to_end(&mut content).unwrap();
        content
    }

    #[test]
    fn the_texture_has_the_sides_of_the_head_and_the_hat() {
        let skin = RgbaImage::from_fn(64, 64, |x, y| image::Rgba([x as u8, y as u8, 0, 255]));
        let head = head_texture(&skin);
        assert_eq!(head.dimensions(), (48, 16));
        // The face, the face of the hat, the top of the head, the bottom of the hat
        for ((x, y), from) in
            [((8, 0), (8, 8)), ((8, 8), (40, 8)), ((32, 0), (8, 0)), ((47, 15), (55, 7))]
        {
            assert_eq!(head.get_pixel(x, y).0[..2], [from.0, from.1]);
        }
    }

    #[tokio::test]
    async fn the_pack_shows_the_defined_heads() {
        let folder = tempfile::tempdir().unwrap();
        let url = format!("{MINECRAFT_SKIN_SERVER_URL}{HASH}");
        let skin = RgbaImage::from_pixel(64, 64, image::Rgba([1, 2, 3, 255]));
        answer(&url, png(&skin));
        cache_skull_skin(folder.path(), HASH).await.unwrap();
        cache_skull_skin(folder.path(), HASH).await.unwrap();
        assert_eq!(requests(&url), 1);

        let skulls = [Arc::new(CustomSkull::new(HASH).unwrap())];
        let pack = create_resource_pack(folder.path(), &skulls).unwrap();

        // The loader accepts it
        let loaded = ResourcePackLoader::read_pack(&pack).unwrap();
        assert_eq!(loaded.manifest().header.uuid, pack_uuids(&skulls)[0]);

        let texture = truncate_hash(HASH);
        let skin = file_in(&pack, &format!("textures/blocks/{texture}.png"));
        assert_eq!(image::load_from_memory(&skin).unwrap().width(), 48);
        let json = |path: &str| -> serde_json::Value {
            parse(&file_in(&pack, path))
        };
        assert_eq!(
            json("textures/terrain_texture.json")["texture_data"]
                [format!("geyser.{HASH}_player_skin")]["textures"],
            format!("textures/blocks/{texture}")
        );
        let attachable = json(&format!("attachables/{texture}.json"));
        assert_eq!(
            attachable["minecraft:attachable"]["description"]["identifier"],
            skulls[0].identifier()
        );
        for quadrant in ["a", "b", "c", "d"] {
            json(&format!("models/blocks/player_skull_floor_{quadrant}.geo.json"));
        }
        for path in BASE_FILES {
            if path.ends_with(".json") {
                json(path);
            } else {
                image::load_from_memory(&file_in(&pack, path)).unwrap();
            }
        }

        // It's only created again for other heads
        let created = std::fs::metadata(&pack).unwrap().modified().unwrap();
        assert_eq!(create_resource_pack(folder.path(), &skulls), Some(pack.clone()));
        assert_eq!(std::fs::metadata(&pack).unwrap().modified().unwrap(), created);
        assert!(!has_same_heads(&pack, &[Arc::new(CustomSkull::new("ab").unwrap())]));

        // Nothing is left without heads
        assert_eq!(create_resource_pack(folder.path(), &[]), None);
        assert!(!pack.exists());
        assert!(!skin_file(folder.path(), HASH).exists());
    }

    /// The owner can write anything into the configuration.
    #[test]
    fn a_name_is_never_cut_within_a_character() {
        assert_eq!(truncate_hash(&"ä".repeat(40)), "ä".repeat(32));
        assert_eq!(truncate_hash(&format!("a{}", "ä".repeat(16))), format!("a{}", "ä".repeat(16)));
        assert_eq!(truncate_hash(HASH), &HASH[..32]);
        assert_eq!(truncate_hash("short"), "short");
    }

    fn parse(content: &[u8]) -> serde_json::Value {
        let content = String::from_utf8(content.to_vec()).unwrap();
        serde_json::from_str(&content).unwrap_or_else(|error| panic!("{error}: {content}"))
    }

    #[test]
    fn the_uuids_do_not_depend_on_the_order() {
        let [a, b] = ["ab", "cd"].map(|hash| Arc::new(CustomSkull::new(hash).unwrap()));
        assert_eq!(pack_uuids(&[a.clone(), b.clone()]), pack_uuids(&[b, a]));
    }
}
