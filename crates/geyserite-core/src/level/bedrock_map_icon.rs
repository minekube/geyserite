//! The icons on a map
//!
//! Ported from: org/geysermc/geyser/level/BedrockMapIcon.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/BedrockMapIcon.java

use geyserite_protocol_java::packets::MapIconType;

/// The id of an icon in Bedrock, and its color as ARGB
#[rustfmt::skip]
pub fn bedrock_map_icon(icon: MapIconType) -> (u8, u32) {
    use MapIconType::*;
    let (id, rgb) = match icon {
        Player => (0, 0xffffff),
        Frame => (7, 0xffffff),
        RedMarker => (2, 0xffffff),
        BlueMarker => (3, 0xffffff),
        TargetX => (4, 0x000000), // Doesn't exist on Bedrock, replaced with a black cross
        TargetPoint => (5, 0xffffff),
        PlayerOffMap => (6, 0xffffff),
        PlayerOffLimits => (13, 0xffffff),
        Mansion => (14, 0xffffff),
        Monument => (15, 0xffffff),
        BannerWhite => (13, 0xffffff),
        BannerOrange => (13, 0xf9801d),
        BannerMagenta => (13, 0xc74ebd),
        BannerLightBlue => (13, 0x3ab3da),
        BannerYellow => (13, 0xfed83d),
        BannerLime => (13, 0x80c71f),
        BannerPink => (13, 0xf38baa),
        BannerGray => (13, 0x474f52),
        BannerLightGray => (13, 0x9d9d97),
        BannerCyan => (13, 0x169c9c),
        BannerPurple => (13, 0x8932b8),
        BannerBlue => (13, 0x3c44aa),
        BannerBrown => (13, 0x835432),
        BannerGreen => (13, 0x5e7c16),
        BannerRed => (13, 0xb02e26),
        BannerBlack => (13, 0x1d1d21),
        RedX => (4, 0xffffff),
        VillageDesert => (17, 0xffffff),
        VillagePlains => (18, 0xffffff),
        VillageSavanna => (19, 0xffffff),
        VillageSnowy => (20, 0xffffff),
        VillageTaiga => (21, 0xffffff),
        JungleTemple => (22, 0xffffff),
        SwampHut => (23, 0xffffff),
        TrialChambers => (24, 0xffffff),
        AbandonedCamp => (25, 0xffffff),
        AncientCity => (26, 0xffffff),
        Mineshaft => (27, 0xffffff),
        DesertPyramid => (28, 0xffffff),
        OceanRuinWarm => (29, 0xffffff),
    };
    (id, 0xFF00_0000 | rgb)
}
