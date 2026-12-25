//! The icons on a map
//!
//! Ported from: org/geysermc/geyser/level/BedrockMapIcon.java
//! Ported from: org/geysermc/geyser/registry/loader/MapDecorationsLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/BedrockMapIcon.java

use std::collections::HashMap;
use std::sync::LazyLock;

use geyserite_protocol_java::packets::MapIconType;
use serde::Deserialize;

use crate::util::entity_utils::pascal_to_snake_case;

/// An entry of `map_decorations.json`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct BedrockMapIcon {
    #[serde(rename = "bedrock_id")]
    pub id: u8,
    /// The number in the file has a sign, as in Java
    #[serde(rename = "color", default = "white")]
    argb: i32,
}

fn white() -> i32 {
    -1
}

impl BedrockMapIcon {
    /// `None` if Bedrock has nothing like this icon
    pub fn of(icon: MapIconType) -> Option<&'static Self> {
        ICONS.get(&icon)
    }

    pub fn argb(&self) -> u32 {
        self.argb as u32
    }

    /// Like Java, we don't start if we don't understand the mappings
    pub fn load() {
        tracing::debug!("Loaded {} map decoration mappings", ICONS.len());
    }
}

static ICONS: LazyLock<HashMap<MapIconType, BedrockMapIcon>> = LazyLock::new(|| {
    let mappings: HashMap<String, BedrockMapIcon> =
        serde_json::from_str(&crate::resources::text("mappings/map_decorations.json"))
            .expect("map_decorations.json is valid");
    // The icons are named after their identifier: RedMarker is red_marker
    let icons: HashMap<String, MapIconType> = MapIconType::VALUES
        .iter()
        .map(|icon| (format!("minecraft:{}", pascal_to_snake_case(&format!("{icon:?}"))), *icon))
        .collect();
    mappings
        .into_iter()
        .map(|(name, mapping)| {
            let icon = icons.get(&name).unwrap_or_else(|| panic!("unknown map decoration {name}"));
            (*icon, mapping)
        })
        .collect()
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_have_an_id_and_a_color() {
        let icon = |icon| BedrockMapIcon::of(icon).map(|it| (it.id, it.argb()));
        assert_eq!(icon(MapIconType::Frame), Some((7, 0xFFFF_FFFF)));
        assert_eq!(icon(MapIconType::BannerRed), Some((13, 0xFFB0_2E26)));
        let without: Vec<_> = MapIconType::VALUES.iter().filter(|it| BedrockMapIcon::of(**it).is_none()).collect();
        assert!(without.is_empty(), "{without:?}");
    }
}
