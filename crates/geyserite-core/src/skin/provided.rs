//! The skins Minecraft gives to players without one
//!
//! Ported from: org/geysermc/geyser/skin/ProvidedSkins.java

use std::path::{Path, PathBuf};

use parking_lot::RwLock;
use uuid::Uuid;

use super::provider::{empty_skin, image_size};
use super::types::Skin;

const NAMES: [&str; 9] = ["alex", "ari", "efe", "kai", "makena", "noor", "steve", "sunny", "zuri"];
const COUNT: usize = NAMES.len() * 2;

/// First all slim ones, then all wide ones
static SKINS: RwLock<[Option<Skin>; COUNT]> = RwLock::new([const { None }; COUNT]);

fn model(index: usize) -> &'static str {
    if index < NAMES.len() {
        "slim"
    } else {
        "wide"
    }
}

/// Where the client jar has each skin, and where it is kept.
pub(crate) fn files(config_folder: &Path) -> [(String, PathBuf); COUNT] {
    std::array::from_fn(|index| {
        let file = format!("{}/{}.png", model(index), NAMES[index % NAMES.len()]);
        (
            format!("assets/minecraft/textures/entity/player/{file}"),
            config_folder.join("cache").join("default_player_skins").join(file),
        )
    })
}

/// Loads the ones that were already taken out of the client jar.
pub(crate) fn load(config_folder: &Path) {
    for (index, (_, file)) in files(config_folder).into_iter().enumerate() {
        if !file.exists() {
            continue;
        }
        let image = match image::open(&file) {
            Ok(image) => image.to_rgba8().into_raw(),
            Err(error) => {
                tracing::warn!("Couldn't read the skin {}: {error}", file.display());
                continue;
            }
        };
        if image_size(image.len()).is_some() {
            let name = NAMES[index % NAMES.len()];
            let identifier = format!("geysermc:{name}.png_{}", model(index));
            SKINS.write()[index] = Some(Skin::with_failed(identifier, image, true));
        }
    }
}

/// The skin that Java picks for a player, and whether it is for slim arms.
///
/// Ported from: `ProvidedSkins.getDefaultPlayerSkin`
pub fn default_player_skin(uuid: Uuid) -> (Skin, bool) {
    let index = index(uuid);
    let skin = SKINS.read()[index].clone();
    (skin.unwrap_or_else(empty_skin), index < NAMES.len())
}

fn index(uuid: Uuid) -> usize {
    // `Math.floorMod(uuid.hashCode(), PROVIDED_SKINS.length)`
    let (high, low) = uuid.as_u64_pair();
    let bits = high ^ low;
    let hash = (bits >> 32) as i32 ^ bits as i32;
    hash.rem_euclid(COUNT as i32) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_the_skin_that_belongs_to_the_uuid() {
        let folder = tempfile::tempdir().unwrap();
        // 6 is steve with slim arms, 15 steve with wide ones
        for (index, color) in [(6, 10), (15, 20)] {
            let (_, file) = &files(folder.path())[index];
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            image::RgbaImage::from_pixel(64, 64, image::Rgba([color; 4])).save(file).unwrap();
        }
        load(folder.path());

        let (skin, slim) = default_player_skin(Uuid::from_u128(6));
        assert_eq!((skin.texture_url(), slim), ("geysermc:steve.png_slim", true));
        assert_eq!(skin.skin_data()[0], 10);
        let (skin, slim) = default_player_skin(Uuid::from_u128(18 + 15));
        assert_eq!((skin.texture_url(), slim), ("geysermc:steve.png_wide", false));
        assert!(skin.failed());

        // Not there yet
        assert_eq!(default_player_skin(Uuid::from_u128(0)), (empty_skin(), true));
    }

    #[test]
    fn negative_hashes_pick_a_skin_too() {
        // The hash is -1
        assert_eq!(index(Uuid::from_u128(0xFFFF_FFFF)), 17);
    }
}
