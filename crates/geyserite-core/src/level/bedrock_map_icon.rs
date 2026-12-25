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
        WhiteArrow => (0, 0xffffff),
        GreenArrow => (7, 0xffffff),
        RedArrow => (2, 0xffffff),
        BlueArrow => (3, 0xffffff),
        WhiteCross => (4, 0x000000), // Doesn't exist on Bedrock, replaced with a black cross
        RedPointer => (5, 0xffffff),
        WhiteCircle => (6, 0xffffff),
        SmallWhiteCircle => (13, 0xffffff),
        Mansion => (14, 0xffffff),
        Temple => (15, 0xffffff),
        WhiteBanner => (13, 0xffffff),
        OrangeBanner => (13, 0xf9801d),
        MagentaBanner => (13, 0xc74ebd),
        LightBlueBanner => (13, 0x3ab3da),
        YellowBanner => (13, 0xfed83d),
        LimeBanner => (13, 0x80c71f),
        PinkBanner => (13, 0xf38baa),
        GrayBanner => (13, 0x474f52),
        LightGrayBanner => (13, 0x9d9d97),
        CyanBanner => (13, 0x169c9c),
        PurpleBanner => (13, 0x8932b8),
        BlueBanner => (13, 0x3c44aa),
        BrownBanner => (13, 0x835432),
        GreenBanner => (13, 0x5e7c16),
        RedBanner => (13, 0xb02e26),
        BlackBanner => (13, 0x1d1d21),
        TreasureMarker => (4, 0xffffff),
        DesertVillage => (17, 0xffffff),
        PlainsVillage => (18, 0xffffff),
        SavannaVillage => (19, 0xffffff),
        SnowyVillage => (20, 0xffffff),
        TaigaVillage => (21, 0xffffff),
        JungleTemple => (22, 0xffffff),
        SwampHut => (23, 0xffffff),
        TrialChambers => (24, 0xffffff),
    };
    (id, 0xFF00_0000 | rgb)
}
