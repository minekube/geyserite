//! Ported from: org/geysermc/geyser/registry/mappings/versions/biome/BiomeMappingsReader_v1.java

use std::error::Error;

use geyserite_api::{CustomBiomeAppearance, CustomBiomeDefinition, CustomBiomePrecipitation, Identifier};
use serde_json::Value;
use uuid::Uuid;

use crate::registry::mappings::mappings_reader::{Context, MappingsReader};
use crate::registry::mappings::util::node_reader::{
    color, float, geyser_identifier, identifier, non_empty_string, MappingResult, Node, ReadResult,
};

/// Reads `biomes` mappings with `format_version: 1`
///
/// Colors are in `effects` and `attributes` as in a Java biome, so what is there can be copied.
/// What only Bedrock has is in `geyser`.
pub struct BiomeMappingsReaderV1;

impl MappingsReader<Identifier, CustomBiomeDefinition> for BiomeMappingsReaderV1 {
    fn read(&self, context: &mut Context<'_, Identifier, CustomBiomeDefinition>) {
        for (key, value) in context.sorted_mappings() {
            if !value.is_object() {
                context.report_error(format!("custom biome key {key} was not an object!"));
                continue;
            }
            let biome = read_biome(key, value, context.pack_uuid).map_err(|error| error.to_string());
            if let Err(error) = biome.and_then(|(java, definition)| context.accept(java, definition)) {
                context.report_error(format!("failed reading custom biome {key}: {error}"));
            }
        }
    }
}

fn read_biome(
    key: &str,
    value: &Value,
    pack_uuid: Option<Uuid>,
) -> Result<(Identifier, CustomBiomeDefinition), Box<dyn Error>> {
    let java_identifier = Identifier::parse(key)?;
    let biome = Node::new(value, format!("biome {java_identifier}"));
    let geyser = object(&biome, "geyser")?;

    let bedrock_identifier = match &geyser {
        Some(geyser) => geyser.optional("bedrock_identifier", geyser_identifier)?,
        None => None,
    };
    let mut definition = match bedrock_identifier {
        Some(bedrock_identifier) => CustomBiomeDefinition::new(bedrock_identifier)?,
        None => CustomBiomeDefinition::derived(&java_identifier),
    };
    if let Some(geyser) = &geyser {
        for tag in geyser.optional_array("tags", non_empty_string)?.unwrap_or_default() {
            definition = definition.with_tag(tag)?;
        }
    }

    let appearance = read_appearance(&biome, geyser.as_ref())?;
    if appearance != CustomBiomeAppearance::default() {
        if pack_uuid.is_some() {
            let error = "the file names a pack_uuid that provides the visuals; remove them";
            return Err(biome.error("reading appearance values", error).into());
        }
        definition = definition.with_appearance(appearance)?;
    }
    if let Some(pack_uuid) = pack_uuid {
        definition = definition.with_pack_uuid(pack_uuid);
    }
    Ok((java_identifier, definition))
}

fn read_appearance(biome: &Node, geyser: Option<&Node>) -> Result<CustomBiomeAppearance, Box<dyn Error>> {
    let mut appearance = CustomBiomeAppearance::default();
    if let Some(effects) = object(biome, "effects")? {
        for (key, with_color) in [
            ("water_color", CustomBiomeAppearance::with_water_surface_color as fn(_, _) -> _),
            ("grass_color", CustomBiomeAppearance::with_grass_color),
            ("foliage_color", CustomBiomeAppearance::with_foliage_color),
            ("dry_foliage_color", CustomBiomeAppearance::with_dry_foliage_color),
        ] {
            if let Some(color) = effects.optional(key, color)? {
                appearance = with_color(appearance, color);
            }
        }
    }
    if let Some(attributes) = object(biome, "attributes")? {
        for (path, with_color) in [
            ("visual/sky_color", CustomBiomeAppearance::with_sky_color as fn(_, _) -> _),
            ("visual/fog_color", CustomBiomeAppearance::with_fog_color),
            ("visual/water_fog_color", CustomBiomeAppearance::with_water_fog_color),
        ] {
            if let Some(color) = attribute(&attributes, path, color)? {
                appearance = with_color(appearance, color);
            }
        }
        if let Some(distance) = attribute(&attributes, "visual/water_fog_end_distance", float)? {
            appearance = appearance.with_water_fog_end_distance(distance)?;
        }
    }

    // These come last, so they replace the ones of Java
    let Some(geyser) = geyser else { return Ok(appearance) };
    if let Some(opacity) = geyser.optional("water_surface_opacity", float)? {
        appearance = appearance.with_water_surface_opacity(opacity)?;
    }
    if let Some(distance) = geyser.optional("water_fog_end_distance", float)? {
        appearance = appearance.with_water_fog_end_distance(distance)?;
    }
    if let Some(precipitation) = object(geyser, "precipitation")? {
        let kind = precipitation.required("type", identifier)?.try_into()?;
        let density = precipitation.required("density", float)?;
        appearance = appearance.with_precipitation(CustomBiomePrecipitation::new(kind, density)?);
    }
    Ok(appearance)
}

/// Another object in this one, which has the same context in errors
fn object<'a>(node: &Node<'a>, key: &str) -> MappingResult<Option<Node<'a>>> {
    match node.object()?.get(key) {
        None => Ok(None),
        Some(value) if value.is_object() => Ok(Some(node.with(value))),
        Some(_) => Err(node.error(&format!("reading {key}"), &format!("{key} must be an object"))),
    }
}

/// Reads an attribute of the biome. As in Java, `minecraft` is meant if it has no namespace. One
/// that only modifies the value of the dimension has no fixed result, so it is left out.
///
/// Ported from: `GeyserCustomBiomeAppearance.attributeKey`
fn attribute<T>(attributes: &Node, path: &str, reader: impl Fn(&Value) -> ReadResult<T>) -> MappingResult<Option<T>> {
    let all = attributes.object()?;
    let with_namespace = format!("minecraft:{path}");
    let key = if all.contains_key(&with_namespace) { &with_namespace } else { path };
    if all.get(key).is_some_and(Value::is_object) {
        return Ok(None);
    }
    attributes.optional(key, reader)
}

/// Ported from: `CustomBiomesLoaderTest`
#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use geyserite_api::CustomBiomePrecipitationType;
    use serde_json::json;

    use super::*;
    use crate::registry::mappings::mappings_config_reader::MappingsConfigReader;
    use crate::registry::mappings::mappings_reader::read_all;
    use crate::registry::mappings::MappingsType;

    fn load(file: &str) -> HashMap<String, CustomBiomeDefinition> {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("biomes.json"), file).unwrap();
        let mut biomes = HashMap::new();
        let mut consumer = |java: Identifier, definition| {
            biomes.insert(java.to_string(), definition);
            Ok(())
        };
        MappingsConfigReader::load_custom_mappings_from_directory(
            &MappingsType::biomes(),
            folder.path(),
            &mut consumer,
        );
        biomes
    }

    #[test]
    fn a_file_with_a_pack_has_no_appearances() {
        let biomes = load(include_str!("test_custom_biomes_packed.json"));
        assert_eq!(biomes.len(), 2);
        // The pack has the look of its biomes
        assert!(!biomes.contains_key("example:packed_styled"));
        for biome in biomes.values() {
            assert_eq!(biome.appearance(), None);
            assert_eq!(biome.pack_uuid(), Some("8caa1b2a-0b23-4d55-9b46-8a3c2d9f0e11".parse().unwrap()));
        }
    }

    #[test]
    fn a_file_with_a_wrong_pack_is_skipped() {
        assert!(load(include_str!("test_custom_biomes_bad_pack.json")).is_empty());
    }

    #[test]
    fn read_mappings() {
        let biomes = load(include_str!("test_custom_biomes.json"));
        // Without the ones that have a wrong color, a wrong identifier or are no object
        assert_eq!(biomes.len(), 6);
        let bedrock = |java: &str| biomes[java].bedrock_identifier().to_string();
        let tags = |java: &str| biomes[java].tags().iter().cloned().collect::<Vec<_>>();
        assert_eq!(bedrock("example:bare_identifier"), "geyser_custom:bare_biome");
        assert_eq!(bedrock("minecraft:swamp"), "example:swamp_recolor");

        assert_eq!(bedrock("example:reused_identifier"), "example:reused_identifier");
        let reused = biomes["example:reused_identifier"].appearance().unwrap();
        assert_eq!(reused.grass_color(), Some([0x5F, 0x9F, 0x45]));

        // Bedrock can't have the identifier
        let derived = "my_datapack:cave/derived_identifier";
        assert!(bedrock(derived).starts_with("geyser_auto:"));
        assert_eq!(tags(derived), ["overworld"]);
        assert_eq!(biomes[derived].appearance().unwrap().sky_color(), Some([0x12, 0x34, 0x56]));

        let caves = "my_datapack:cave/crystal_caves";
        assert_eq!(bedrock(caves), "my_datapack:crystal_caves");
        assert_eq!(tags(caves), ["monster", "overworld"]);
        let spores = CustomBiomePrecipitation::new(CustomBiomePrecipitationType::BlueSpores, 2.0).unwrap();
        let expected = CustomBiomeAppearance::default()
            .with_sky_color([0x78, 0xA7, 0xFF])
            .with_fog_color([0xC0; 3])
            .with_water_fog_color([5, 5, 0x33])
            // The attribute is a modifier, so this is the one of Geyser
            .with_water_fog_end_distance(48.0)
            .unwrap()
            .with_water_surface_color([0x3F, 0x76, 0xE4])
            .with_water_surface_opacity(0.55)
            .unwrap()
            .with_grass_color([0x5F, 0x9F, 0x45])
            .with_foliage_color([0x4F, 0x8F, 0x3F])
            .with_dry_foliage_color([0x9E, 0x81, 0x4D])
            .with_precipitation(spores);
        assert_eq!(biomes[caves].appearance(), Some(&expected));

        assert_eq!(biomes["example:minimal"].appearance(), None);
        assert!(biomes["example:minimal"].tags().is_empty());
    }

    #[test]
    fn errors_name_the_biome() {
        let mappings = json!({
            "test:a": 1,
            "test:b": { "effects": [] },
            "test:c": { "geyser": { "precipitation": { "type": "rain", "density": 1 } } },
            "test:d": { "geyser": { "water_surface_opacity": 2 } },
            "test:e": { "geyser": { "tags": ["Cold"] } },
            "test:f": { "attributes": { "minecraft:visual/sky_color": "#1", "visual/sky_color": "#123456" } },
            "test G": {},
            "test:h": {},
        });
        let (biomes, errors) = read_all(&BiomeMappingsReaderV1, &mappings);
        assert_eq!(biomes.len(), 1);
        // A space is before the colon
        assert!(errors[0].starts_with("failed reading custom biome test G: "), "{}", errors[0]);
        assert_eq!(errors[1], "custom biome key test:a was not an object!");
        assert_eq!(
            errors[2],
            "failed reading custom biome test:b: While reading effects in biome test:b: effects must be an object"
        );
        assert!(errors[3].contains("minecraft:rain"), "{}", errors[3]);
        assert!(errors[4].ends_with("must be between 0.0 and 1.0, got 2"), "{}", errors[4]);
        assert!(errors[5].ends_with("got Cold"), "{}", errors[5]);
        assert_eq!(
            errors[6],
            "failed reading custom biome test:f: While reading key \"minecraft:visual/sky_color\" in biome test:f: \
             expected color to be an integer or a #rrggbb / #aarrggbb string (node was \"#1\")"
        );
        assert_eq!(errors.len(), 7);
    }
}
