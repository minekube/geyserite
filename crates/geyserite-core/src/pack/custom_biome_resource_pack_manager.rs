//! The resource pack with the look of the custom biomes
//!
//! Ported from: org/geysermc/geyser/pack/CustomBiomeResourcePackManager.java

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use geyserite_api::biome::custom::{CustomBiomeAppearance, CustomBiomeDefinition};
use geyserite_api::Identifier;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use zip::write::SimpleFileOptions;
use zip::{DateTime, ZipWriter};

/// Part of the UUIDs, which don't depend on the manifest. It has to change with the manifest, so
/// that clients download the pack again.
const RESOURCE_PACK_VERSION: i64 = 1;
const PACK_ROOT: &str = "custom_biome_pack/";
/// Vibrant Visuals only mixes in the color of the water if the biome has a water setting. All
/// biomes share this one.
const WATER_IDENTIFIER: &str = "geyser:biome_water";

/// The files of the pack by their paths, in an order that is always the same
type Files = BTreeMap<String, String>;

/// Writes the pack. There is none if no biome has its own look.
///
/// Ported from: `CustomBiomeResourcePackManager.createResourcePack`
pub fn create_resource_pack<'a>(
    config_folder: &Path,
    biomes: impl IntoIterator<Item = &'a CustomBiomeDefinition>,
) -> Option<PathBuf> {
    let pack = config_folder.join("cache").join("custom_biomes.mcpack");
    let files = files(biomes);
    if files.is_empty() {
        let _ = std::fs::remove_file(&pack);
        return None;
    }
    tracing::info!("Creating custom biome resource pack.");
    if let Err(error) = write_pack(&pack, &files) {
        tracing::error!(
            "Unable to create the custom biome resource pack! The looks of custom biomes will be missing. {error}"
        );
        let _ = std::fs::remove_file(&pack);
        return None;
    }
    Some(pack)
}

fn write_pack(pack: &Path, files: &Files) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(folder) = pack.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut zip = ZipWriter::new(std::fs::File::create(pack)?);
    // Always the same time, so that the same files give the same pack
    let options = SimpleFileOptions::default().last_modified_time(DateTime::default());
    let manifest = ("manifest.json".to_owned(), manifest(pack_uuids(files)));
    for (path, content) in std::iter::once((&manifest.0, &manifest.1)).chain(files) {
        zip.start_file(format!("{PACK_ROOT}{path}"), options)?;
        zip.write_all(content.as_bytes())?;
    }
    zip.finish()?;
    Ok(())
}

fn files<'a>(biomes: impl IntoIterator<Item = &'a CustomBiomeDefinition>) -> Files {
    let mut files = Files::new();
    for biome in biomes {
        let Some(appearance) = biome.appearance() else { continue };
        let key = asset_key(biome.bedrock_identifier());
        files.insert(
            format!("biomes/{key}.client_biome.json"),
            client_biome(biome.bedrock_identifier(), appearance, &key),
        );
        if let Some(fog) = fog(appearance, &key) {
            files.insert(format!("fogs/{key}.fog.json"), fog);
        }
        if let Some(color) = appearance.sky_color() {
            files.insert(format!("atmospherics/{key}.json"), atmosphere(color, &key));
        }
        if appearance.water_surface_color().is_some() {
            files.insert("water/biome_water.water.json".to_owned(), water());
        }
    }
    files
}

/// Identifiers may have characters that paths in a pack can't have
fn asset_key(bedrock_identifier: &Identifier) -> String {
    let hash = Sha256::digest(bedrock_identifier.to_string());
    hash[..16].iter().map(|byte| format!("{byte:02x}")).collect()
}

fn client_biome(identifier: &Identifier, appearance: &CustomBiomeAppearance, key: &str) -> String {
    let mut components = Map::new();
    let mut add = |name: &str, component: Value| components.insert(format!("minecraft:{name}"), component);
    if let Some(color) = appearance.sky_color() {
        add("sky_color", json!({ "sky_color": hex(color) }));
        add("atmosphere_identifier", json!({ "atmosphere_identifier": format!("geyser:atmo_{key}") }));
    }
    if has_air_fog(appearance) || has_water_fog(appearance) {
        add("fog_appearance", json!({ "fog_identifier": format!("geyser:fog_{key}") }));
    }
    let mut water = Map::new();
    if let Some(color) = appearance.water_surface_color() {
        water.insert("surface_color".to_owned(), hex(color).into());
        add("water_identifier", json!({ "water_identifier": WATER_IDENTIFIER }));
    }
    if let Some(opacity) = appearance.water_surface_opacity() {
        water.insert("surface_opacity".to_owned(), opacity.into());
    }
    if !water.is_empty() {
        add("water_appearance", water.into());
    }
    for (name, color) in [
        ("grass_appearance", appearance.grass_color()),
        ("foliage_appearance", appearance.foliage_color()),
        ("dry_foliage_color", appearance.dry_foliage_color()),
    ] {
        if let Some(color) = color {
            add(name, json!({ "color": hex(color) }));
        }
    }
    if let Some(precipitation) = appearance.precipitation() {
        add("precipitation", json!({ precipitation.kind().name(): precipitation.density() }));
    }
    let client_biome =
        json!({ "description": { "identifier": identifier.to_string() }, "components": components });
    json!({ "format_version": "1.21.120", "minecraft:client_biome": client_biome }).to_string()
}

fn has_air_fog(appearance: &CustomBiomeAppearance) -> bool {
    appearance.fog_color().is_some()
}

fn has_water_fog(appearance: &CustomBiomeAppearance) -> bool {
    appearance.water_fog_color().is_some() || appearance.water_fog_end_distance().is_some()
}

/// The client takes its own fog for each kind that is not in here. What is in here has to be
/// complete, so a missing value of the fog under water is the one that Java has.
fn fog(appearance: &CustomBiomeAppearance, key: &str) -> Option<String> {
    let mut distance = Map::new();
    if let Some(color) = appearance.fog_color() {
        let fog = |start: f64, end: f64, color| {
            json!({ "fog_start": start, "fog_end": end, "fog_color": hex(color), "render_distance_type": "render" })
        };
        distance.insert("air".to_owned(), fog(0.92, 1.0, color));
        // It replaces the one in the air when it rains, and would be grey otherwise
        distance.insert("weather".to_owned(), fog(0.23, 0.7, darkened_by_rain(color)));
    }
    if has_water_fog(appearance) {
        let color = hex(appearance.water_fog_color().unwrap_or([5, 5, 51]));
        let water = json!({
            "fog_start": 0.0,
            "fog_end": appearance.water_fog_end_distance().unwrap_or(96.0),
            "fog_color": color,
            "render_distance_type": "fixed",
            // As in vanilla when the camera gets into water
            "transition_fog": {
                "init_fog": {
                    "fog_start": 0.0,
                    "fog_end": 0.01,
                    "fog_color": color,
                    "render_distance_type": "fixed",
                },
                "min_percent": 0.25,
                "mid_seconds": 5,
                "mid_percent": 0.6,
                "max_seconds": 30,
            },
        });
        distance.insert("water".to_owned(), water);
    }
    if distance.is_empty() {
        return None;
    }
    let settings = json!({ "description": { "identifier": format!("geyser:fog_{key}") }, "distance": distance });
    Some(json!({ "format_version": "1.16.100", "minecraft:fog_settings": settings }).to_string())
}

/// Java multiplies the fog with `#7F7F99` in full rain
fn darkened_by_rain(color: [u8; 3]) -> [u8; 3] {
    let rain = [127, 127, 153];
    std::array::from_fn(|index| (u16::from(color[index]) * rain[index] / 255) as u8)
}

/// Vibrant Visuals doesn't use the color of the sky, but an atmosphere. This is the one of vanilla
/// with another color during the day.
fn atmosphere([red, green, blue]: [u8; 3], key: &str) -> String {
    crate::resources::text("bedrock/custom_biome_pack/atmosphere_settings.json")
        .replace("${identifier}", &format!("geyser:atmo_{key}"))
        .replace("${zenith_color}", &format!("[{red}, {green}, {blue}]"))
}

fn water() -> String {
    let settings =
        json!({ "description": { "identifier": WATER_IDENTIFIER }, "biome_water_color_contribution": 1.0 });
    // The first version that has this contribution
    json!({ "format_version": "1.26.0", "minecraft:water_settings": settings }).to_string()
}

fn manifest([header, module]: [Uuid; 2]) -> String {
    let manifest = json!({
        "format_version": 2,
        "header": {
            "name": "Geyser Custom Biomes",
            "description": "Client-side visuals for custom biomes registered through the Geyser API",
            "uuid": header,
            "version": [1, 0, 0],
            // For the format of the water, which every supported client has
            "min_engine_version": [1, 26, 0],
        },
        "modules": [{ "type": "resources", "uuid": module, "version": [1, 0, 0] }],
        // Without it, the client doesn't load what is for Vibrant Visuals
        "capabilities": ["pbr"],
    });
    manifest.to_string()
}

/// Bedrock doesn't download a pack again that it has with the same UUIDs, so they depend on the
/// files.
fn pack_uuids(files: &Files) -> [Uuid; 2] {
    let mut digest = Sha256::new_with_prefix(RESOURCE_PACK_VERSION.to_be_bytes());
    for (path, content) in files {
        digest.update(path);
        digest.update(content);
    }
    let digest: [u8; 32] = digest.finalize().into();
    [0, 16].map(|start| Uuid::from_slice(&digest[start..start + 16]).expect("it's 16 bytes"))
}

fn hex([red, green, blue]: [u8; 3]) -> String {
    format!("#{red:02X}{green:02X}{blue:02X}")
}

/// Ported from: `CustomBiomeResourcePackManagerTest`
#[cfg(test)]
mod tests {
    use std::io::Read;

    use geyserite_api::biome::custom::{CustomBiomePrecipitation, CustomBiomePrecipitationType};
    use zip::ZipArchive;

    use super::*;
    use crate::registry::loader::ResourcePackLoader;

    fn biome(name: &str) -> CustomBiomeDefinition {
        CustomBiomeDefinition::new(Identifier::parse(name).unwrap()).unwrap()
    }

    fn styled(name: &str, appearance: CustomBiomeAppearance) -> CustomBiomeDefinition {
        biome(name).with_appearance(appearance).unwrap()
    }

    fn everything_but_fog() -> CustomBiomeAppearance {
        let ash = CustomBiomePrecipitation::new(CustomBiomePrecipitationType::WhiteAsh, 2.0).unwrap();
        CustomBiomeAppearance::default()
            .with_sky_color([0x78, 0xA7, 0xFF])
            .with_water_surface_color([0, 0xFF, 0xFF])
            .with_water_surface_opacity(0.55)
            .unwrap()
            .with_water_fog_color([5, 5, 0x33])
            .with_water_fog_end_distance(48.0)
            .unwrap()
            .with_grass_color([0x5F, 0x9F, 0x45])
            .with_foliage_color([0x4F, 0x8F, 0x3F])
            .with_dry_foliage_color([0x9E, 0x81, 0x4D])
            .with_precipitation(ash)
    }

    fn read(pack: &Path) -> BTreeMap<String, Value> {
        let mut zip = ZipArchive::new(std::fs::File::open(pack).unwrap()).unwrap();
        let mut files = BTreeMap::new();
        for index in 0..zip.len() {
            let mut file = zip.by_index(index).unwrap();
            let mut content = String::new();
            file.read_to_string(&mut content).unwrap();
            let path = file.name().unwrap().strip_prefix(PACK_ROOT).unwrap().to_owned();
            files.insert(path, serde_json::from_str(&content).unwrap());
        }
        files
    }

    fn float(value: &Value) -> f32 {
        value.as_f64().unwrap() as f32
    }

    #[test]
    fn the_pack_has_what_a_biome_sets() {
        let folder = tempfile::tempdir().unwrap();
        let pack =
            create_resource_pack(folder.path(), &[styled("test:styled", everything_but_fog()), biome("test:plain")])
                .unwrap();
        let files = read(&pack);
        let key = asset_key(&Identifier::parse("test:styled").unwrap());
        assert_eq!(
            files.keys().cloned().collect::<Vec<_>>(),
            [
                format!("atmospherics/{key}.json"),
                format!("biomes/{key}.client_biome.json"),
                format!("fogs/{key}.fog.json"),
                "manifest.json".to_owned(),
                "water/biome_water.water.json".to_owned(),
            ]
        );

        let biome = &files[&format!("biomes/{key}.client_biome.json")]["minecraft:client_biome"];
        assert_eq!(biome["description"]["identifier"], "test:styled");
        assert_eq!(
            biome["components"],
            json!({
                "minecraft:sky_color": { "sky_color": "#78A7FF" },
                "minecraft:atmosphere_identifier": { "atmosphere_identifier": format!("geyser:atmo_{key}") },
                "minecraft:fog_appearance": { "fog_identifier": format!("geyser:fog_{key}") },
                "minecraft:water_appearance": { "surface_color": "#00FFFF", "surface_opacity": 0.55f32 },
                "minecraft:water_identifier": { "water_identifier": "geyser:biome_water" },
                "minecraft:grass_appearance": { "color": "#5F9F45" },
                "minecraft:foliage_appearance": { "color": "#4F8F3F" },
                "minecraft:dry_foliage_color": { "color": "#9E814D" },
                "minecraft:precipitation": { "white_ash": 2.0 },
            })
        );

        let water = &files["water/biome_water.water.json"];
        assert_eq!(water["format_version"], "1.26.0");
        assert_eq!(water["minecraft:water_settings"]["description"]["identifier"], "geyser:biome_water");
        assert_eq!(water["minecraft:water_settings"]["biome_water_color_contribution"], 1.0);

        let fog = &files[&format!("fogs/{key}.fog.json")]["minecraft:fog_settings"];
        assert_eq!(fog["description"]["identifier"], format!("geyser:fog_{key}"));
        // Only the fog under water was set
        assert_eq!(fog["distance"].as_object().unwrap().len(), 1);
        assert_eq!(fog["distance"]["water"]["fog_color"], "#050533");
        assert_eq!(fog["distance"]["water"]["fog_end"], 48.0);

        let atmosphere = &files[&format!("atmospherics/{key}.json")]["minecraft:atmosphere_settings"];
        assert_eq!(atmosphere["description"]["identifier"], format!("geyser:atmo_{key}"));
        // The night stays as in vanilla
        let day = [120, 167, 255];
        let night = [40, 40, 40];
        assert_eq!(
            atmosphere["sky_zenith_color"],
            json!({ "0.000000": day, "0.199685": day, "0.352560": night, "0.644880": night, "0.800315": day })
        );
    }

    #[test]
    fn missing_values_of_the_fog_are_those_of_java() {
        let appearance = CustomBiomeAppearance::default;
        let distance = |appearance| {
            let fog: Value = serde_json::from_str(&fog(&appearance, "key").unwrap()).unwrap();
            fog["minecraft:fog_settings"]["distance"].clone()
        };
        let only_end = distance(appearance().with_water_fog_end_distance(12.0).unwrap());
        let only_color = distance(appearance().with_water_fog_color([0x2E, 0x8B, 0x57]));
        for (fog, color, end) in [(only_end, "#050533", 12.0), (only_color, "#2E8B57", 96.0)] {
            assert_eq!((&fog["water"]["fog_color"], &fog["water"]["fog_end"]), (&color.into(), &end.into()));
            let transition = &fog["water"]["transition_fog"];
            assert_eq!(transition["init_fog"]["fog_color"], color);
            assert_eq!(transition["max_seconds"], 30);
        }

        let air = distance(appearance().with_fog_color([0x80; 3]));
        assert!(air.get("water").is_none());
        for (kind, color, start, end) in [("air", "#808080", 0.92, 1.0), ("weather", "#3F3F4C", 0.23, 0.7)] {
            let fog = &air[kind];
            assert_eq!(fog["fog_color"], color);
            assert_eq!((float(&fog["fog_start"]), float(&fog["fog_end"])), (start, end));
        }
        assert!(fog(&appearance().with_grass_color([1, 2, 3]), "key").is_none());
    }

    #[test]
    fn the_uuids_follow_the_content() {
        let folder = tempfile::tempdir().unwrap();
        let create = |appearance| {
            let pack = create_resource_pack(folder.path(), &[styled("test:styled", appearance)]).unwrap();
            // The loader accepts it
            let loaded = ResourcePackLoader::read_pack(&pack).unwrap();
            let manifest = read(&pack).remove("manifest.json").unwrap();
            assert_eq!(manifest["header"]["uuid"], loaded.uuid().to_string());
            assert_eq!(manifest["header"]["min_engine_version"], json!([1, 26, 0]));
            assert_eq!(manifest["capabilities"], json!(["pbr"]));
            let module = manifest["modules"][0]["uuid"].clone();
            assert_ne!(manifest["header"]["uuid"], module);
            (loaded.uuid(), module, std::fs::read(&pack).unwrap())
        };
        let first = create(everything_but_fog());
        assert_eq!(create(everything_but_fog()), first);
        let other = create(CustomBiomeAppearance::default().with_sky_color([0x12, 0x34, 0x56]));
        assert_ne!(other.0, first.0);
        assert_ne!(other.1, first.1);
    }

    #[test]
    fn an_old_pack_is_removed() {
        let folder = tempfile::tempdir().unwrap();
        let pack = create_resource_pack(folder.path(), &[styled("test:styled", everything_but_fog())]).unwrap();
        assert!(pack.exists());
        assert_eq!(create_resource_pack(folder.path(), &[biome("test:plain")]), None);
        assert!(!pack.exists());
    }
}
