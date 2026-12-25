//! The trim of armor
//!
//! Ported from: org/geysermc/geyser/item/type/ArmorItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/ArmorItem.java

use std::collections::HashMap;

use geyserite_protocol_java::data::{DataComponents, TrimMaterialHolder};
use geyserite_protocol_java::packets::TrimPatternHolder;

use crate::registry::java::{JavaRegistries, JavaRegistryProvider};

/// Ported from: `ArmorItem.translateComponentsToBedrock`
pub fn translate_trim(
    components: &DataComponents,
    registries: &JavaRegistryProvider,
    tag: &mut HashMap<String, nbtx::Value>,
) {
    let Some(trim) = components.get_trim() else { return };
    // Bedrock has no way to describe one that isn't in the registries
    let (TrimMaterialHolder::RegistryId(material), TrimPatternHolder::RegistryId(pattern)) =
        (&trim.material, &trim.pattern)
    else {
        tracing::debug!("Unable to translate non-id trim: {trim:?}");
        return;
    };
    let material = registries.registry(JavaRegistries::TRIM_MATERIAL).key(*material);
    let pattern = registries.registry(JavaRegistries::TRIM_PATTERN).key(*pattern);
    let (Some(material), Some(pattern)) = (material, pattern) else {
        tracing::debug!("Unknown trim material/pattern: {trim:?}");
        return;
    };
    // Bedrock wants them without a namespace, also those of a data pack
    let path = |id: &str| {
        let path = id.split_once(':').map_or(id, |(_, path)| path);
        nbtx::Value::String(path.to_string())
    };
    tag.insert(
        "Trim".to_string(),
        nbtx::Value::Compound(HashMap::from([
            ("Material".to_string(), path(material)),
            ("Pattern".to_string(), path(pattern)),
        ])),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::cache::registry::JavaRegistryTagCache;
    use geyserite_protocol_java::data::{ArmorTrim, TrimMaterial as ProtoTrimMaterial};
    use geyserite_protocol_java::packets::{TrimPattern as ProtoTrimPattern, TrimPatternHolder};

    /// Registries with a material and a pattern that both have the ID 1
    fn registries_with(material: &str, pattern: &str) -> JavaRegistryProvider {
        let empty = || Some(nbtx::Value::Compound(HashMap::new()));
        let cache = JavaRegistryTagCache::default();
        cache.set_for_test(&[
            ("minecraft:trim_material", &[("minecraft:iron", None), (material, empty())]),
            ("minecraft:trim_pattern", &[("minecraft:dune", None), (pattern, empty())]),
        ]);
        cache.get()
    }

    /// A real armor item with a resolvable trim produces the exact Bedrock `"Trim"` NBT
    /// compound Java's `ArmorItem.translateComponentsToBedrock` would - proving the full
    /// path, not just that the code compiles/runs. Also exercises commit 57f9beccc's
    /// unconditional namespace strip: the pattern isn't vanilla, but both must end up as the
    /// bare path.
    #[test]
    fn test_apply_trim_emits_correct_material_and_pattern() {
        let registries = registries_with("amethyst", "civilization:frost_trim");
        let mut components = DataComponents::new();
        components.set_trim(ArmorTrim {
            material: TrimMaterialHolder::RegistryId(1),
            pattern: TrimPatternHolder::RegistryId(1),
        });

        let mut tag: HashMap<String, nbtx::Value> = HashMap::new();
        translate_trim(&components, &registries, &mut tag);

        let trim = match tag.get("Trim") {
            Some(nbtx::Value::Compound(c)) => c,
            other => panic!("expected Trim compound, got {other:?}"),
        };
        assert_eq!(
            trim.get("Material"),
            Some(&nbtx::Value::String("amethyst".to_string()))
        );
        assert_eq!(
            trim.get("Pattern"),
            Some(&nbtx::Value::String("frost_trim".to_string()))
        );
    }

    /// No trim component at all -> no "Trim" key, and nothing else in `tag` is touched.
    #[test]
    fn test_apply_trim_noop_when_no_trim_component() {
        let registries = JavaRegistryProvider::default();
        let components = DataComponents::new();
        let mut tag: HashMap<String, nbtx::Value> = HashMap::new();
        tag.insert("Unbreakable".to_string(), nbtx::Value::Byte(1));

        translate_trim(&components, &registries, &mut tag);

        assert!(!tag.contains_key("Trim"));
        assert_eq!(tag.len(), 1);
    }

    /// A non-id (custom/inline) material holder must not resolve - matches commit
    /// 811db3076's null-check (`trim.material().isId()`), not a panic or a bogus compound.
    #[test]
    fn test_apply_trim_skips_custom_material_holder() {
        let registries = registries_with("amethyst", "coast");
        let mut components = DataComponents::new();
        components.set_trim(ArmorTrim {
            material: TrimMaterialHolder::Custom(ProtoTrimMaterial {
                palette_id: "custom_material".to_string(),
                description: String::new(),
            }),
            pattern: TrimPatternHolder::RegistryId(1),
        });

        let mut tag: HashMap<String, nbtx::Value> = HashMap::new();
        translate_trim(&components, &registries, &mut tag);

        assert!(!tag.contains_key("Trim"));
    }

    /// A non-id (custom/inline) pattern holder must not resolve either.
    #[test]
    fn test_apply_trim_skips_custom_pattern_holder() {
        let registries = registries_with("amethyst", "coast");
        let mut components = DataComponents::new();
        components.set_trim(ArmorTrim {
            material: TrimMaterialHolder::RegistryId(1),
            pattern: TrimPatternHolder::Custom(ProtoTrimPattern {
                asset_id: "custom_pattern".to_string(),
                description: String::new(),
                decal: false,
            }),
        });

        let mut tag: HashMap<String, nbtx::Value> = HashMap::new();
        translate_trim(&components, &registries, &mut tag);

        assert!(!tag.contains_key("Trim"));
    }

    /// A registry id that isn't actually loaded (e.g. stale/unknown) must not resolve -
    /// matches Java's `material != null && pattern != null` guard.
    #[test]
    fn test_apply_trim_skips_unresolvable_id() {
        let registries = registries_with("amethyst", "coast");
        let mut components = DataComponents::new();
        components.set_trim(ArmorTrim {
            material: TrimMaterialHolder::RegistryId(999),
            pattern: TrimPatternHolder::RegistryId(1),
        });

        let mut tag: HashMap<String, nbtx::Value> = HashMap::new();
        translate_trim(&components, &registries, &mut tag);

        assert!(!tag.contains_key("Trim"));
    }
}
