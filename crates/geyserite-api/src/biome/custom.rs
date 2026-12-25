//! Bedrock biomes for Java biomes, for example of data packs, with their own colors and fog
//!
//! Ported from: org/geysermc/geyser/api/biome/custom/CustomBiomeAppearance.java
//! Ported from: org/geysermc/geyser/api/biome/custom/CustomBiomeDefinition.java
//! Ported from: org/geysermc/geyser/api/biome/custom/CustomBiomePrecipitation.java
//! Ported from: org/geysermc/geyser/biome/custom/GeyserCustomBiomeAppearance.java
//! Ported from: org/geysermc/geyser/biome/custom/GeyserCustomBiomeDefinition.java
//! Ported from: org/geysermc/geyser/biome/custom/GeyserCustomBiomePrecipitation.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/biome/custom

use std::collections::BTreeSet;

use sha2::{Digest, Sha256};
use thiserror::Error;
use uuid::Uuid;

use crate::Identifier;

/// For identifiers that Geyser makes up
const AUTO_NAMESPACE: &str = "geyser_auto";

#[derive(Debug, Clone, PartialEq, Error)]
pub enum CustomBiomeError {
    #[error("Bedrock biome identifiers may only have a-z, 0-9, '.', '_' and '-' on both sides of the ':', got {0}")]
    InvalidIdentifier(Identifier),
    #[error("Custom biomes cannot use the minecraft namespace: {0}")]
    MinecraftNamespace(Identifier),
    #[error("The geyser_auto namespace is reserved for Geyser: {0}")]
    GeyserNamespace(Identifier),
    #[error("Biome tags may only have a-z, 0-9, '.', '_' and one ':' after a namespace, got {0}")]
    InvalidTag(String),
    #[error("Biome tags cannot use the minecraft namespace: {0}")]
    MinecraftTag(String),
    #[error("A biome appearance must set at least one value")]
    EmptyAppearance,
    #[error("Water surface opacity must be between 0.0 and 1.0, got {0}")]
    WaterSurfaceOpacity(f32),
    #[error("Water fog end distance must be finite and non-negative, got {0}")]
    WaterFogEndDistance(f32),
    #[error("Precipitation density must be finite and non-negative, got {0}")]
    PrecipitationDensity(f32),
    #[error("Unsupported precipitation type {0}, must be ash, white_ash, red_spores or blue_spores")]
    PrecipitationType(Identifier),
}

/// A custom Bedrock biome. It is shown in place of the Java biome it is registered for in the
/// [`GeyserDefineCustomBiomesEvent`](crate::GeyserDefineCustomBiomesEvent).
///
/// Rain and snow follow the climate that the server gives the Java biome. What Java varies inside
/// of one biome, such as the height where snow starts, is only roughly the same.
#[derive(Debug, Clone, PartialEq)]
pub struct CustomBiomeDefinition {
    bedrock_identifier: Identifier,
    tags: BTreeSet<String>,
    appearance: Option<CustomBiomeAppearance>,
    pack_uuid: Option<Uuid>,
}

impl CustomBiomeDefinition {
    /// Unlike in Java, the identifier can't have a `/`. The `minecraft` and `geyser_auto`
    /// namespaces are reserved.
    pub fn new(bedrock_identifier: Identifier) -> Result<Self, CustomBiomeError> {
        if !is_bedrock_identifier(&bedrock_identifier) {
            return Err(CustomBiomeError::InvalidIdentifier(bedrock_identifier));
        }
        if bedrock_identifier.is_vanilla() {
            return Err(CustomBiomeError::MinecraftNamespace(bedrock_identifier));
        }
        if bedrock_identifier.namespace() == AUTO_NAMESPACE {
            return Err(CustomBiomeError::GeyserNamespace(bedrock_identifier));
        }
        Ok(Self::with_identifier(bedrock_identifier))
    }

    /// Uses the identifier of the Java biome that the definition is for. If Bedrock can't have it,
    /// the identifier is a hash in the `geyser_auto` namespace, as others could end up the same if
    /// only the wrong characters were replaced.
    pub fn derived(java_identifier: &Identifier) -> Self {
        Self::new(java_identifier.clone()).unwrap_or_else(|_| {
            let hash = Sha256::digest(java_identifier.to_string());
            let path: String = hash[..16].iter().map(|byte| format!("{byte:02x}")).collect();
            Self::with_identifier(Identifier::new(AUTO_NAMESPACE, path).expect("it is a valid path"))
        })
    }

    fn with_identifier(bedrock_identifier: Identifier) -> Self {
        Self { bedrock_identifier, tags: BTreeSet::new(), appearance: None, pack_uuid: None }
    }

    /// Adds a tag of Bedrock. Spawn rules, for example, can ask for it with `has_biome_tag`.
    pub fn with_tag(mut self, tag: impl Into<String>) -> Result<Self, CustomBiomeError> {
        let tag = tag.into();
        let is_valid = |part: &str| {
            !part.is_empty() && part.chars().all(|c| matches!(c, 'a'..='z' | '0'..='9' | '_' | '.'))
        };
        let (namespace, path) = tag.split_once(':').unwrap_or(("", &tag));
        if !is_valid(path) || (tag.contains(':') && !is_valid(namespace)) {
            return Err(CustomBiomeError::InvalidTag(tag));
        }
        if namespace == crate::DEFAULT_NAMESPACE {
            return Err(CustomBiomeError::MinecraftTag(tag));
        }
        self.tags.insert(tag);
        Ok(self)
    }

    /// How the biome looks. Geyser puts that into a resource pack for the clients. Without it, the
    /// biome has the default look or that of another resource pack.
    pub fn with_appearance(mut self, appearance: CustomBiomeAppearance) -> Result<Self, CustomBiomeError> {
        if appearance == CustomBiomeAppearance::default() {
            return Err(CustomBiomeError::EmptyAppearance);
        }
        self.appearance = Some(appearance);
        Ok(self)
    }

    /// Names the resource pack that gives the biome its look. Geyser warns if there is no such pack.
    pub fn with_pack_uuid(mut self, pack_uuid: Uuid) -> Self {
        self.pack_uuid = Some(pack_uuid);
        self
    }

    pub fn bedrock_identifier(&self) -> &Identifier {
        &self.bedrock_identifier
    }

    pub fn tags(&self) -> &BTreeSet<String> {
        &self.tags
    }

    pub fn appearance(&self) -> Option<&CustomBiomeAppearance> {
        self.appearance.as_ref()
    }

    pub fn pack_uuid(&self) -> Option<Uuid> {
        self.pack_uuid
    }
}

fn is_bedrock_identifier(identifier: &Identifier) -> bool {
    [identifier.namespace(), identifier.path()].into_iter().all(|part| {
        !part.is_empty() && part.chars().all(|c| matches!(c, 'a'..='z' | '0'..='9' | '.' | '_' | '-'))
    })
}

/// How a custom biome looks. A value that is not set is the default of the client.
///
/// Colors are red, green and blue. What is said about Vibrant Visuals is how Bedrock 1.26.63 does
/// it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CustomBiomeAppearance {
    sky_color: Option<[u8; 3]>,
    fog_color: Option<[u8; 3]>,
    water_surface_color: Option<[u8; 3]>,
    water_surface_opacity: Option<f32>,
    water_fog_color: Option<[u8; 3]>,
    water_fog_end_distance: Option<f32>,
    grass_color: Option<[u8; 3]>,
    foliage_color: Option<[u8; 3]>,
    dry_foliage_color: Option<[u8; 3]>,
    precipitation: Option<CustomBiomePrecipitation>,
}

macro_rules! colors {
    ($($(#[$doc:meta])* $color:ident $with_color:ident)*) => {$(
        $(#[$doc])*
        pub fn $with_color(mut self, color: [u8; 3]) -> Self {
            self.$color = Some(color);
            self
        }

        pub fn $color(&self) -> Option<[u8; 3]> {
            self.$color
        }
    )*};
}

impl CustomBiomeAppearance {
    colors! {
        /// Vibrant Visuals only uses it above the player during the day
        sky_color with_sky_color
        /// The fog in the distance, which is darker when it rains. Vibrant Visuals doesn't use it.
        fog_color with_fog_color
        /// Vibrant Visuals mixes it into its own color of the water
        water_surface_color with_water_surface_color
        /// The fog under water. If only its distance is set, it is `#050533` as in Java. Vibrant
        /// Visuals only uses it for what is near.
        water_fog_color with_water_fog_color
        /// Without it, the client takes a color that fits to the climate
        grass_color with_grass_color
        /// Without it, the client takes a color that fits to the climate
        foliage_color with_foliage_color
        dry_foliage_color with_dry_foliage_color
    }

    /// From 0 to 1. Vibrant Visuals doesn't use it.
    pub fn with_water_surface_opacity(mut self, opacity: f32) -> Result<Self, CustomBiomeError> {
        if !(0.0..=1.0).contains(&opacity) {
            return Err(CustomBiomeError::WaterSurfaceOpacity(opacity));
        }
        self.water_surface_opacity = Some(opacity);
        Ok(self)
    }

    /// After how many blocks nothing can be seen under water. If only the color of the fog is set,
    /// it is 96 as in Java.
    pub fn with_water_fog_end_distance(mut self, distance: f32) -> Result<Self, CustomBiomeError> {
        if !distance.is_finite() || distance < 0.0 {
            return Err(CustomBiomeError::WaterFogEndDistance(distance));
        }
        self.water_fog_end_distance = Some(distance);
        Ok(self)
    }

    pub fn with_precipitation(mut self, precipitation: CustomBiomePrecipitation) -> Self {
        self.precipitation = Some(precipitation);
        self
    }

    pub fn water_surface_opacity(&self) -> Option<f32> {
        self.water_surface_opacity
    }

    pub fn water_fog_end_distance(&self) -> Option<f32> {
        self.water_fog_end_distance
    }

    pub fn precipitation(&self) -> Option<CustomBiomePrecipitation> {
        self.precipitation
    }
}

/// Ash or spores in the air of a biome. Rain and snow follow the climate instead.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CustomBiomePrecipitation {
    kind: CustomBiomePrecipitationType,
    density: f32,
}

impl CustomBiomePrecipitation {
    /// The density isn't negative. The basalt deltas have white ash with a density of 2.
    pub fn new(kind: CustomBiomePrecipitationType, density: f32) -> Result<Self, CustomBiomeError> {
        if !density.is_finite() || density < 0.0 {
            return Err(CustomBiomeError::PrecipitationDensity(density));
        }
        Ok(Self { kind, density })
    }

    pub fn kind(&self) -> CustomBiomePrecipitationType {
        self.kind
    }

    pub fn density(&self) -> f32 {
        self.density
    }
}

/// The client may get more of them later
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CustomBiomePrecipitationType {
    /// As in the soul sand valley
    Ash,
    /// As in the basalt deltas
    WhiteAsh,
    /// As in the crimson forest
    RedSpores,
    /// As in the warped forest
    BlueSpores,
}

impl CustomBiomePrecipitationType {
    const ALL: [Self; 4] = [Self::Ash, Self::WhiteAsh, Self::RedSpores, Self::BlueSpores];

    /// The name that Bedrock has for it
    pub fn name(self) -> &'static str {
        match self {
            Self::Ash => "ash",
            Self::WhiteAsh => "white_ash",
            Self::RedSpores => "red_spores",
            Self::BlueSpores => "blue_spores",
        }
    }
}

impl TryFrom<Identifier> for CustomBiomePrecipitationType {
    type Error = CustomBiomeError;

    /// For example `minecraft:ash`
    fn try_from(identifier: Identifier) -> Result<Self, CustomBiomeError> {
        let has_name = |kind: &Self| identifier.is_vanilla() && identifier.path() == kind.name();
        Self::ALL.into_iter().find(has_name).ok_or(CustomBiomeError::PrecipitationType(identifier))
    }
}

/// Ported from: `CustomBiomeDefinitionTest`
#[cfg(test)]
mod tests {
    use super::*;

    fn id(identifier: &str) -> Identifier {
        Identifier::parse(identifier).unwrap()
    }

    #[test]
    fn a_definition_needs_a_free_bedrock_identifier_and_valid_tags() {
        for identifier in ["minecraft:plains", "my_datapack:cave/deep_caves", "geyser_auto:abc123"] {
            assert!(CustomBiomeDefinition::new(id(identifier)).is_err(), "{identifier}");
        }
        let biome = CustomBiomeDefinition::new(id("test:biome")).unwrap();
        for tag in ["Uppercase", "minecraft:cold", ":", "a:b:c", "", "a:", ":a"] {
            assert!(biome.clone().with_tag(tag).is_err(), "{tag}");
        }
        let tags = ["cold", "own:animal", "monster"];
        let biome = tags.into_iter().try_fold(biome, CustomBiomeDefinition::with_tag).unwrap();
        // Not in the order they were added
        assert_eq!(biome.tags().iter().collect::<Vec<_>>(), ["cold", "monster", "own:animal"]);
        assert_eq!(biome.with_appearance(CustomBiomeAppearance::default()), Err(CustomBiomeError::EmptyAppearance));
    }

    #[test]
    fn an_identifier_that_bedrock_cannot_have_is_hashed() {
        let derived = |java| CustomBiomeDefinition::derived(&id(java)).bedrock_identifier().to_string();
        assert_eq!(derived("test:biome"), "test:biome");
        // The start of the SHA-256 of the identifier
        assert_eq!(derived("my_datapack:cave/deep_caves"), "geyser_auto:229a1ac449d7f7258e021e31111cec2d");
        assert_eq!(derived("minecraft:plains"), "geyser_auto:5083d0984d86847b631c5145af46cdc6");
    }

    #[test]
    fn values_that_the_client_cannot_show_are_refused() {
        let appearance = CustomBiomeAppearance::default();
        for opacity in [1.5, -0.1, f32::NAN] {
            assert!(appearance.clone().with_water_surface_opacity(opacity).is_err());
        }
        for distance in [-1.0, f32::INFINITY, f32::NAN] {
            assert!(appearance.clone().with_water_fog_end_distance(distance).is_err());
        }
        for density in [-0.5, f32::NAN] {
            assert!(CustomBiomePrecipitation::new(CustomBiomePrecipitationType::Ash, density).is_err());
        }
        for kind in ["minecraft:dust", "test:ash"] {
            assert!(CustomBiomePrecipitationType::try_from(id(kind)).is_err(), "{kind}");
        }
        let kind = CustomBiomePrecipitationType::try_from(id("white_ash"));
        assert_eq!(kind, Ok(CustomBiomePrecipitationType::WhiteAsh));
        // One value is enough
        let appearance = appearance.with_water_fog_color([5, 5, 0x33]);
        let biome = CustomBiomeDefinition::derived(&id("test:biome")).with_appearance(appearance.clone()).unwrap();
        assert_eq!(biome.appearance(), Some(&appearance));
        assert_eq!((appearance.water_fog_color(), appearance.sky_color()), (Some([5, 5, 0x33]), None));
    }
}
