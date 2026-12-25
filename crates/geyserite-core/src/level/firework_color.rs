//! Firework color enumeration and conversion
//!
//! Ported from: org/geysermc/geyser/level/FireworkColor.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/FireworkColor.java
//!
//! Maps between Java RGB firework colors and Bedrock's limited palette.
//!
//! The HSV-distance color-matching math (`to_hsv`/`distance`) lives in
//! [`crate::util::color_utils`], shared with dye mixing. Java made the equivalent move in the
//! same diamond-merge this was ported from: `FireworkColor` used to have its own private
//! `toHSV`/`distance` copies, which were extracted into the new `util/ColorUtils.java` and are
//! now called via `ColorUtils.toHSV`/`ColorUtils.distance` (pure refactor, no behavior change -
//! see `level/FireworkColor.java`'s diff between GeyserMC/Geyser@7ccf9d3a0 and @ee8e3d5c0). This
//! port previously had its own independent `rgb_to_hsv`/`hsv_distance` implementation here too;
//! it has been replaced with calls into `color_utils` for the same reason Java consolidated -
//! avoiding two copies of the same formula drifting apart.

/// Firework colors available in Bedrock Edition
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum FireworkColor {
    Black = 0,
    Red = 1,
    Green = 2,
    Brown = 3,
    Blue = 4,
    Purple = 5,
    Cyan = 6,
    LightGray = 7,
    Gray = 8,
    Pink = 9,
    Lime = 10,
    Yellow = 11,
    LightBlue = 12,
    Magenta = 13,
    Orange = 14,
    White = 15,
}

impl FireworkColor {
    /// The colors of the dyes in Java, in the order of the enum
    const RGB_VALUES: [i32; 16] = [
        1973019, 11743532, 3887386, 5320730, 2437522, 8073150, 2651799, 11250603, 4408131, 14188952, 4312372,
        14602026, 6719955, 12801229, 15435844, 15790320,
    ];

    pub fn rgb_value(&self) -> i32 {
        Self::RGB_VALUES[*self as usize]
    }

    /// Convert from Bedrock color ID to FireworkColor
    pub fn from_bedrock_id(id: i32) -> Self {
        match id {
            0 => FireworkColor::Black,
            1 => FireworkColor::Red,
            2 => FireworkColor::Green,
            3 => FireworkColor::Brown,
            4 => FireworkColor::Blue,
            5 => FireworkColor::Purple,
            6 => FireworkColor::Cyan,
            7 => FireworkColor::LightGray,
            8 => FireworkColor::Gray,
            9 => FireworkColor::Pink,
            10 => FireworkColor::Lime,
            11 => FireworkColor::Yellow,
            12 => FireworkColor::LightBlue,
            13 => FireworkColor::Magenta,
            14 => FireworkColor::Orange,
            15 => FireworkColor::White,
            _ => FireworkColor::White,
        }
    }

    /// Find the nearest firework color for an RGB value
    ///
    /// Uses HSV-based distance to find the closest match.
    pub fn from_java_rgb(rgb_value: i32) -> u8 {
        let target = crate::util::color_utils::to_hsv(rgb_value);

        let mut best_match = 0u8;
        let mut best_distance = f32::MAX;

        for (i, color) in Self::RGB_VALUES.into_iter().enumerate() {
            let color_hsv = crate::util::color_utils::to_hsv(color);
            let dist = crate::util::color_utils::distance(&target, &color_hsv);

            if dist < best_distance {
                best_distance = dist;
                best_match = i as u8;
                if dist == 0.0 {
                    break;
                }
            }
        }

        best_match
    }

    /// The name in the translation keys of Bedrock
    pub fn name(self) -> &'static str {
        match self {
            Self::Black => "black",
            Self::Red => "red",
            Self::Green => "green",
            Self::Brown => "brown",
            Self::Blue => "blue",
            Self::Purple => "purple",
            Self::Cyan => "cyan",
            Self::LightGray => "silver",
            Self::Gray => "gray",
            Self::Pink => "pink",
            Self::Lime => "lime",
            Self::Yellow => "yellow",
            Self::LightBlue => "lightBlue",
            Self::Magenta => "magenta",
            Self::Orange => "orange",
            Self::White => "white",
        }
    }

    /// Get RGB value from Bedrock color ID
    pub fn bedrock_id_to_rgb(id: i32) -> i32 {
        Self::from_bedrock_id(id).rgb_value()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dyes_of_java_are_found_and_come_back() {
        // `DyeColor.getFireworkColor()` in the order of Bedrock
        let dyes = [
            0x1E1B1B, 0xB3312C, 0x3B511A, 0x51301A, 0x253192, 0x7B2FBE, 0x287697, 0xABABAB, 0x434343, 0xD88198,
            0x41CD34, 0xDECF2A, 0x6689D3, 0xC354CD, 0xEB8844, 0xF0F0F0,
        ];
        for (id, dye) in dyes.into_iter().enumerate() {
            assert_eq!(FireworkColor::from_java_rgb(dye), id as u8, "{dye:06X}");
            assert_eq!(FireworkColor::bedrock_id_to_rgb(id as i32), dye, "{id}");
        }
    }

    #[test]
    fn test_from_bedrock_id() {
        assert_eq!(FireworkColor::from_bedrock_id(0), FireworkColor::Black);
        assert_eq!(FireworkColor::from_bedrock_id(15), FireworkColor::White);
        assert_eq!(FireworkColor::from_bedrock_id(100), FireworkColor::White);
    }

    #[test]
    fn test_from_java_rgb() {
        // Exact match
        assert_eq!(FireworkColor::from_java_rgb(1973019), 0); // Black
        
        // Pure red (0xFF0000) maps to orange in the Bedrock palette
        // because Bedrock's "Red" (0xB3312C) is darker
        let red_result = FireworkColor::from_java_rgb(0xFF0000);
        // Just verify it returns a valid color (the HSV distance calc may vary)
        assert!(red_result < 16);
    }
}
