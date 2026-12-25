//! The icons on a map
//!
//! Ported from: org/geysermc/geyser/level/BedrockMapIcon.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/BedrockMapIcon.java

use geyserite_protocol_java::packets::MapIconType as Icon;

/// The id of an icon in Bedrock, and its color as ARGB
#[rustfmt::skip]
pub fn bedrock_map_icon(icon: Icon) -> (u8, u32) {
    let (id, rgb) = match icon {
        Icon::Player => (0, 0xffffff),
        Icon::Frame => (7, 0xffffff),
        Icon::RedMarker => (2, 0xffffff),
        Icon::BlueMarker => (3, 0xffffff),
        Icon::TargetX => (4, 0x000000),
        Icon::TargetPoint => (5, 0xffffff),
        Icon::PlayerOffMap => (6, 0xffffff),
        Icon::PlayerOffLimits => (13, 0xffffff),
        Icon::Mansion => (14, 0xffffff),
        Icon::Monument => (15, 0xffffff),
        Icon::BannerWhite => (13, 0xffffff),
        Icon::BannerOrange => (13, 0xf9801d),
        Icon::BannerMagenta => (13, 0xc74ebd),
        Icon::BannerLightBlue => (13, 0x3ab3da),
        Icon::BannerYellow => (13, 0xfed83d),
        Icon::BannerLime => (13, 0x80c71f),
        Icon::BannerPink => (13, 0xf38baa),
        Icon::BannerGray => (13, 0x474f52),
        Icon::BannerLightGray => (13, 0x9d9d97),
        Icon::BannerCyan => (13, 0x169c9c),
        Icon::BannerPurple => (13, 0x8932b8),
        Icon::BannerBlue => (13, 0x3c44aa),
        Icon::BannerBrown => (13, 0x835432),
        Icon::BannerGreen => (13, 0x5e7c16),
        Icon::BannerRed => (13, 0xb02e26),
        Icon::BannerBlack => (13, 0x1d1d21),
        Icon::RedX => (4, 0xffffff),
        Icon::VillageDesert => (17, 0xffffff),
        Icon::VillagePlains => (18, 0xffffff),
        Icon::VillageSavanna => (19, 0xffffff),
        Icon::VillageSnowy => (20, 0xffffff),
        Icon::VillageTaiga => (21, 0xffffff),
        Icon::JungleTemple => (22, 0xffffff),
        Icon::SwampHut => (23, 0xffffff),
        Icon::TrialChambers => (24, 0xffffff),
        Icon::AbandonedCamp => (25, 0xffffff),
        Icon::AncientCity => (26, 0xffffff),
        Icon::DesertPyramid => (28, 0xffffff),
        Icon::Mineshaft => (27, 0xffffff),
        Icon::OceanRuinWarm => (29, 0xffffff),
    };
    (id, 0xFF00_0000 | rgb)
}
