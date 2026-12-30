//! Skins, capes and the shape they are shown with
//!
//! Ported from: org/geysermc/geyser/api/skin/Skin.java
//! Ported from: org/geysermc/geyser/api/skin/Cape.java
//! Ported from: org/geysermc/geyser/api/skin/SkinGeometry.java
//! Ported from: org/geysermc/geyser/api/skin/SkinData.java

use std::sync::{Arc, LazyLock};

use super::picture::Picture;
use super::textures::Textures;

/// A player skin
#[derive(Debug, Clone, PartialEq)]
pub struct Skin {
    /// The URL or ID of the texture
    pub texture_url: Arc<str>,
    pub skin_data: Picture,
    /// Whether this only stands in for a skin that couldn't be loaded
    pub failed: bool,
}

impl Skin {
    pub fn new(texture_url: impl Into<Arc<str>>, skin_data: impl Into<Picture>) -> Self {
        Self::with_failed(texture_url, skin_data, false)
    }

    pub fn with_failed(texture_url: impl Into<Arc<str>>, skin_data: impl Into<Picture>, failed: bool) -> Self {
        Self { texture_url: texture_url.into(), skin_data: skin_data.into(), failed }
    }

    pub fn texture_url(&self) -> &str {
        &self.texture_url
    }

    /// The RGBA pixels, which are unpacked for each call
    pub fn skin_data(&self) -> Vec<u8> {
        self.skin_data.pixels()
    }

    pub fn failed(&self) -> bool {
        self.failed
    }
}

/// A player cape
#[derive(Debug, Clone, PartialEq)]
pub struct Cape {
    /// The URL of the texture
    pub texture_url: Arc<str>,
    pub cape_id: Arc<str>,
    /// Empty for no cape
    pub cape_data: Picture,
    /// Whether there is no cape because it couldn't be loaded
    pub failed: bool,
}

impl Cape {
    pub fn new(texture_url: impl Into<Arc<str>>, cape_id: impl Into<Arc<str>>, cape_data: impl Into<Picture>) -> Self {
        Self::with_failed(texture_url, cape_id, cape_data, false)
    }

    pub fn with_failed(
        texture_url: impl Into<Arc<str>>,
        cape_id: impl Into<Arc<str>>,
        cape_data: impl Into<Picture>,
        failed: bool,
    ) -> Self {
        Self { texture_url: texture_url.into(), cape_id: cape_id.into(), cape_data: cape_data.into(), failed }
    }

    pub fn texture_url(&self) -> &str {
        &self.texture_url
    }

    pub fn cape_id(&self) -> &str {
        &self.cape_id
    }

    /// The RGBA pixels, which are unpacked for each call
    pub fn cape_data(&self) -> Vec<u8> {
        self.cape_data.pixels()
    }

    pub fn failed(&self) -> bool {
        self.failed
    }

    /// `SkinProvider.EMPTY_CAPE`
    pub fn empty() -> Self {
        static EMPTY: LazyLock<Cape> = LazyLock::new(|| Cape::with_failed("", "no-cape", Vec::new(), true));
        EMPTY.clone()
    }
}

/// The model a skin is put on
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SkinGeometry {
    /// JSON that names the geometry
    pub geometry_name: Arc<str>,
    /// JSON with the geometry itself, blank for the one players normally have
    pub geometry_data: Arc<str>,
}

/// The same geometry for everyone who asks for it
macro_rules! shared_geometry {
    ($name:literal, $data:expr $(,)?) => {{
        static GEOMETRY: LazyLock<SkinGeometry> = LazyLock::new(|| SkinGeometry::named($name, $data));
        GEOMETRY.clone()
    }};
}

impl SkinGeometry {
    pub fn new(geometry_name: impl Into<Arc<str>>, geometry_data: impl Into<Arc<str>>) -> Self {
        Self { geometry_name: geometry_name.into(), geometry_data: geometry_data.into() }
    }

    fn named(name: &str, geometry_data: &str) -> Self {
        Self::new(format!("{{\"geometry\" :{{\"default\" :\"{name}\"}}}}"), geometry_data)
    }

    pub fn geometry_name(&self) -> &str {
        &self.geometry_name
    }

    pub fn geometry_data(&self) -> &str {
        &self.geometry_data
    }

    /// Wide arms, like Steve
    pub fn wide() -> Self {
        shared_geometry!("geometry.humanoid.custom", "")
    }

    /// Slim arms, like Alex
    pub fn slim() -> Self {
        shared_geometry!("geometry.humanoid.customSlim", "")
    }

    pub fn for_model(slim: bool) -> Self {
        if slim {
            Self::slim()
        } else {
            Self::wide()
        }
    }

    /// `SkinProvider.SKULL_GEOMETRY`: only a head, for skulls that are blocks
    pub fn skull() -> Self {
        shared_geometry!(
            "geometry.humanoid.customskull",
            &crate::resources::text("bedrock/skin/geometry.humanoid.customskull.json"),
        )
    }

    /// `SkinProvider.WEARING_CUSTOM_SKULL`: a player whose head is as big as a skull
    pub fn wearing_custom_skull() -> Self {
        shared_geometry!(
            "geometry.humanoid.wearingCustomSkull",
            &crate::resources::text("bedrock/skin/geometry.humanoid.wearingCustomSkull.json"),
        )
    }

    /// `SkinProvider.WEARING_CUSTOM_SKULL_SLIM`
    pub fn wearing_custom_skull_slim() -> Self {
        shared_geometry!(
            "geometry.humanoid.wearingCustomSkullSlim",
            &crate::resources::text("bedrock/skin/geometry.humanoid.wearingCustomSkullSlim.json"),
        )
    }
}

impl SkinGeometry {
    /// A player with the ears of the extension ThirdPartyCosmetics
    ///
    /// Ported from: `EarsFetcher.geometry`
    pub(crate) fn ears(slim: bool) -> Self {
        if slim {
            shared_geometry!(
                "geometry.humanoid.earsSlim",
                &crate::resources::text("extras/geometry.humanoid.earsSlim.json")
            )
        } else {
            shared_geometry!("geometry.humanoid.ears", &crate::resources::text("extras/geometry.humanoid.ears.json"))
        }
    }
}

impl Default for SkinGeometry {
    fn default() -> Self {
        Self::wide()
    }
}

/// Everything about how a player looks
#[derive(Debug, Clone, PartialEq)]
pub struct SkinData {
    pub skin: Skin,
    pub cape: Cape,
    pub geometry: SkinGeometry,
}

impl SkinData {
    pub fn new(skin: Skin, cape: Cape, geometry: SkinGeometry) -> Self {
        Self { skin, cape, geometry }
    }

    pub fn skin(&self) -> &Skin {
        &self.skin
    }

    pub fn cape(&self) -> &Cape {
        &self.cape
    }

    pub fn geometry(&self) -> &SkinGeometry {
        &self.geometry
    }
}

/// Floodgate gives this skin to Bedrock players on servers in online mode until theirs is
/// uploaded. Nobody is meant to see it.
const DEFAULT_FLOODGATE_STEVE: &str =
    "https://textures.minecraft.net/texture/31f477eb1a7beee631c2ca64d06f8f68fa93a3386d04452ab27f43acdf1b60cb";

/// Where to get the looks of a Java player
///
/// Ported from: `SkinManager.GameProfileData`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameProfileData {
    pub skin_url: String,
    pub cape_url: Option<String>,
    pub is_slim: bool,
}

impl GameProfileData {
    pub fn from_textures(textures: Option<&Textures>) -> Option<Self> {
        let textures = textures?;
        let skin = textures.skin.as_ref()?;
        let skin_url = to_https(&skin.url);
        if skin_url == DEFAULT_FLOODGATE_STEVE {
            return None;
        }
        Some(Self {
            skin_url,
            cape_url: textures.cape.as_ref().map(|cape| to_https(&cape.url)),
            is_slim: skin.is_slim(),
        })
    }
}

/// Ported from: `WebUtils.toHttps`
pub(crate) fn to_https(url: &str) -> String {
    match url.strip_prefix("http://") {
        Some(rest) => format!("https://{rest}"),
        None => url.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{engine::general_purpose::STANDARD, Engine};

    fn textures(json: &str) -> Textures {
        Textures::parse(&STANDARD.encode(json)).unwrap()
    }

    #[test]
    fn a_profile_names_skin_cape_and_model() {
        let textures = textures(
            r#"{"textures":{"SKIN":{"url":"http://textures.minecraft.net/texture/abc","metadata":{"model":"slim"}},"CAPE":{"url":"http://textures.minecraft.net/texture/cape"}}}"#,
        );
        assert_eq!(
            GameProfileData::from_textures(Some(&textures)),
            Some(GameProfileData {
                skin_url: "https://textures.minecraft.net/texture/abc".to_string(),
                cape_url: Some("https://textures.minecraft.net/texture/cape".to_string()),
                is_slim: true,
            })
        );
    }

    #[test]
    fn the_placeholder_of_floodgate_counts_as_no_skin() {
        let json =
            format!(r#"{{"textures":{{"SKIN":{{"url":"{}"}}}}}}"#, DEFAULT_FLOODGATE_STEVE.replace("https", "http"));
        assert_eq!(GameProfileData::from_textures(Some(&textures(&json))), None);
    }

    #[test]
    fn geometries_bring_the_shape_they_name() {
        for geometry in
            [SkinGeometry::skull(), SkinGeometry::wearing_custom_skull(), SkinGeometry::wearing_custom_skull_slim()]
        {
            let name: serde_json::Value = serde_json::from_str(geometry.geometry_name()).unwrap();
            let data: serde_json::Value = serde_json::from_str(geometry.geometry_data()).unwrap();
            let name = name["geometry"]["default"].as_str().unwrap();
            // Either as the key, or as the identifier in the newer format
            let identifier = &data["minecraft:geometry"][0]["description"]["identifier"];
            assert!(data.get(name).is_some() || identifier == name, "{name}");
        }
        assert_eq!(
            SkinGeometry::slim().geometry_name(),
            "{\"geometry\" :{\"default\" :\"geometry.humanoid.customSlim\"}}"
        );
    }
}
