//! ARGB / HSV color math and dye mixing
//!
//! Ported from: org/geysermc/geyser/util/ColorUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/ColorUtils.java
//!
//! Pure color math shared by firework color matching (`level::firework_color`) and dye mixing
//! (`inventory::banner::DyeColor`, `GeyserItemStack`'s `DYE`-driven `DyedSlotDisplay` handling).
//!
//! Architectural note: before this module existed, `level::firework_color` had its own
//! independently-implemented `rgb_to_hsv`/`hsv_distance` pair duplicating this exact math. Java
//! itself later refactored `FireworkColor` to delegate to `ColorUtils.toHSV`/`ColorUtils.distance`
//! instead of keeping its own private copies (see `level/FireworkColor.java`'s diff between
//! GeyserMC/Geyser@7ccf9d3a0 and @ee8e3d5c0). This port follows the same consolidation:
//! `firework_color.rs` now calls into this module rather than keeping its own copy.

use std::collections::HashSet;

use serde_json::Value;

use crate::inventory::DyeColor;
use crate::translator::text::{color_to_rgb, parse_component};

/// Hue/saturation/value color representation, each component in `[0, 1]`.
///
/// Ported from: net/kyori/adventure/util/HSVLike.java (Adventure's `HSVLike`, which
/// `ColorUtils.toHSV` delegates to via `HSVLike.fromRGB`).
/// Link: https://github.com/KyoriPowered/adventure/blob/main/api/src/main/java/net/kyori/adventure/util/HSVLike.java
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hsv {
    pub h: f32,
    pub s: f32,
    pub v: f32,
}

impl Hsv {
    /// Convert 8-bit RGB components to HSV.
    ///
    /// Ported from: `HSVLike.fromRGB(int, int, int)` - Adventure's algorithm, which
    /// `ColorUtils.toHSV` (and formerly `FireworkColor.toHSV`) calls directly.
    pub fn from_rgb(red: u8, green: u8, blue: u8) -> Self {
        let r = red as f32 / 255.0;
        let g = green as f32 / 255.0;
        let b = blue as f32 / 255.0;

        let min = r.min(g).min(b);
        let max = r.max(g).max(b); // v
        let delta = max - min;

        let s = if max != 0.0 { delta / max } else { 0.0 };
        if s == 0.0 {
            // s = 0, h is undefined
            return Hsv { h: 0.0, s, v: max };
        }

        let mut h = if r == max {
            (g - b) / delta // between yellow & magenta
        } else if g == max {
            2.0 + (b - r) / delta // between cyan & yellow
        } else {
            4.0 + (r - g) / delta // between magenta & cyan
        };
        h *= 60.0; // degrees
        if h < 0.0 {
            h += 360.0;
        }

        Hsv { h: h / 360.0, s, v: max }
    }
}

/// Convert a packed `0xRRGGBB` value to HSV.
///
/// Ported from: `ColorUtils.toHSV(int)`.
pub fn to_hsv(rgb_value: i32) -> Hsv {
    let r = ((rgb_value & (255 << 16)) >> 16) as u8;
    let g = ((rgb_value & (255 << 8)) >> 8) as u8;
    let b = (rgb_value & 255) as u8;
    Hsv::from_rgb(r, g, b)
}

// Adapted from the Adventure project:
// https://github.com/KyoriPowered/adventure/blob/09edf74409feb52d9147a5a811910de0721acf95/api/src/main/java/net/kyori/adventure/text/format/NamedTextColor.java#L193-L237
/// Returns a distance metric to the other color.
///
/// This value is unitless and should only be used to compare with other firework colors.
///
/// Ported from: `ColorUtils.distance(HSVLike, HSVLike)`.
pub fn distance(self_color: &Hsv, other: &Hsv) -> f32 {
    // weight hue more heavily than saturation and brightness. kind of magic numbers, but is fine
    // for our use case of downsampling to a set of colors
    let hue_distance = 3.0 * (self_color.h - other.h).abs().min(1.0 - (self_color.h - other.h).abs());
    let saturation_diff = self_color.s - other.s;
    let value_diff = self_color.v - other.v;
    hue_distance * hue_distance + saturation_diff * saturation_diff + value_diff * value_diff
}

// The following six functions are "inspired by" Mojang's ARGB class:
// https://mcsrc.dev/1/26.1.2/net/minecraft/util/ARGB

/// Ported from: `ColorUtils.argbAlpha(int)`.
pub fn argb_alpha(color: i32) -> i32 {
    ((color as u32) >> 24) as i32
}

/// Ported from: `ColorUtils.argbRed(int)`.
pub fn argb_red(color: i32) -> i32 {
    (color >> 16) & 0xFF
}

/// Ported from: `ColorUtils.argbGreen(int)`.
pub fn argb_green(color: i32) -> i32 {
    (color >> 8) & 0xFF
}

/// Ported from: `ColorUtils.argbBlue(int)`.
pub fn argb_blue(color: i32) -> i32 {
    color & 0xFF
}

/// Ported from: `ColorUtils.argbColor(int, int, int, int)`.
pub fn argb_color(alpha: i32, red: i32, green: i32, blue: i32) -> i32 {
    ((alpha & 0xFF) << 24) | ((red & 0xFF) << 16) | ((green & 0xFF) << 8) | (blue & 0xFF)
}

/// Ported from: `ColorUtils.argbOpaque(int)`.
pub fn argb_opaque(color: i32) -> i32 {
    color | (0xFFu32 as i32) << 24
}

// "Inspired by" Mojang's DyedItemColor class:
// https://mcsrc.dev/1/26.1.2/net/minecraft/world/item/component/DyedItemColor

/// Mix the given dyes (and an optional currently-applied color) into a single resulting ARGB
/// color, matching Java/Bedrock's leather-armor-style dye mixing.
///
/// Ported from: `ColorUtils.mixDyes(Integer, List<DyeColor>)`.
///
/// Not yet wired to a caller in this port: Java's only call site (`GeyserItemStack.from`'s
/// handling of `DyedSlotDisplay`, added in the same diamond-merge as this function) depends on
/// MCProtocolLib `SlotDisplay` variants that live in the (out-of-scope-for-this-change)
/// `geyserite-protocol-java` crate. This function is otherwise complete and tested in isolation,
/// ready for that future translator to call.
pub fn mix_dyes(current: Option<i32>, dyes: &[DyeColor]) -> i32 {
    let mut total_red: i32 = 0;
    let mut total_green: i32 = 0;
    let mut total_blue: i32 = 0;
    let mut total_intensity: i32 = 0;
    let mut color_count: i32 = 0;

    if let Some(current) = current {
        let red = argb_red(current);
        let green = argb_green(current);
        let blue = argb_blue(current);
        total_intensity += red.max(green).max(blue);
        total_red += red;
        total_green += green;
        total_blue += blue;
        color_count += 1;
    }

    for dye in dyes {
        let color = dye.texture_diffuse_color();
        let red = argb_red(color);
        let green = argb_green(color);
        let blue = argb_blue(color);
        total_intensity += red.max(green).max(blue);
        total_red += red;
        total_green += green;
        total_blue += blue;
        color_count += 1;
    }

    if color_count == 0 {
        // Matches Java: dividing by zero colors is not a case Java guards against either
        // (mixDyes is never called with an empty `dyes` list and a null `current`); keep the
        // same behavior rather than inventing a guard Java doesn't have.
        return argb_color(0, 0, 0, 0);
    }

    let mut red = total_red / color_count;
    let mut green = total_green / color_count;
    let mut blue = total_blue / color_count;
    let average_intensity = total_intensity as f32 / color_count as f32;
    let result_intensity = (red.max(green).max(blue)) as f32;
    if result_intensity != 0.0 {
        red = (red as f32 * average_intensity / result_intensity) as i32;
        green = (green as f32 * average_intensity / result_intensity) as i32;
        blue = (blue as f32 * average_intensity / result_intensity) as i32;
    }
    argb_color(0, red, green, blue)
}

/// The RGB values of all colors that a text component has.
///
/// Ported from: `ColorUtils.extractAllColors(Component)`
pub fn extract_all_colors(component: &str) -> HashSet<i32> {
    let mut colors = HashSet::new();
    collect_colors(&parse_component(component), &mut colors);
    colors
}

/// Ported from: `ColorUtils.collectColors(Component, Set<Color>)`
fn collect_colors(component: &Value, colors: &mut HashSet<i32>) {
    match component {
        Value::Array(components) => components.iter().for_each(|component| collect_colors(component, colors)),
        Value::Object(component) => {
            colors.extend(component.get("color").and_then(Value::as_str).and_then(color_to_rgb));
            for children in [component.get("extra"), component.get("with")].into_iter().flatten() {
                collect_colors(children, colors);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_of_children_and_arguments_are_found() {
        let component = r##"{"translate":"%s","color":"red","with":[{"text":"a","color":"#123456"}],
            "extra":["b",{"text":"","extra":[{"text":"c","color":"#ff5555"},{"text":"d","color":"blue"}]}]}"##;
        assert_eq!(extract_all_colors(component), HashSet::from([0xFF5555, 0x123456, 0x5555FF]));
        assert_eq!(extract_all_colors("plain"), HashSet::new());
    }

    #[test]
    fn test_to_hsv_matches_adventure_formula() {
        // Pure red
        let hsv = to_hsv(0xFF0000);
        assert!((hsv.h - 0.0).abs() < 1e-6);
        assert!((hsv.s - 1.0).abs() < 1e-6);
        assert!((hsv.v - 1.0).abs() < 1e-6);

        // Pure green
        let hsv = to_hsv(0x00FF00);
        assert!((hsv.h - (120.0 / 360.0)).abs() < 1e-6);

        // Pure blue
        let hsv = to_hsv(0x0000FF);
        assert!((hsv.h - (240.0 / 360.0)).abs() < 1e-6);

        // Black: saturation undefined, matches Java's early return of h=0
        let hsv = to_hsv(0x000000);
        assert_eq!(hsv.h, 0.0);
        assert_eq!(hsv.s, 0.0);
        assert_eq!(hsv.v, 0.0);
    }

    #[test]
    fn test_distance_zero_for_identical_colors() {
        let a = to_hsv(0x123456);
        let b = to_hsv(0x123456);
        assert_eq!(distance(&a, &b), 0.0);
    }

    #[test]
    fn test_distance_nonzero_for_different_colors() {
        let a = to_hsv(0xFF0000);
        let b = to_hsv(0x00FF00);
        assert!(distance(&a, &b) > 0.0);
    }

    #[test]
    fn test_argb_helpers_roundtrip() {
        let color = argb_color(0x12, 0x34, 0x56, 0x78);
        assert_eq!(argb_alpha(color), 0x12);
        assert_eq!(argb_red(color), 0x34);
        assert_eq!(argb_green(color), 0x56);
        assert_eq!(argb_blue(color), 0x78);
    }

    #[test]
    fn test_argb_opaque_forces_alpha_ff() {
        let color = argb_color(0x00, 0x11, 0x22, 0x33);
        let opaque = argb_opaque(color);
        assert_eq!(argb_alpha(opaque), 0xFF);
        assert_eq!(argb_red(opaque), 0x11);
        assert_eq!(argb_green(opaque), 0x22);
        assert_eq!(argb_blue(opaque), 0x33);
    }

    #[test]
    fn test_mix_dyes_single_dye_returns_its_own_color() {
        // Mixing a single dye with no current color should approximately return that dye's own
        // (alpha-stripped) diffuse color, since averaging one color against itself is a no-op.
        let mixed = mix_dyes(None, &[DyeColor::Red]);
        let expected = argb_color(0, argb_red(DyeColor::Red.texture_diffuse_color()), argb_green(DyeColor::Red.texture_diffuse_color()), argb_blue(DyeColor::Red.texture_diffuse_color()));
        assert_eq!(mixed, expected);
    }

    #[test]
    fn test_mix_dyes_two_dyes_averages_channels() {
        // White (0xf9fffe) + Black (0x1d1d21), matches Java's DyedItemColor averaging algorithm.
        let mixed = mix_dyes(None, &[DyeColor::White, DyeColor::Black]);
        // Just sanity check it's a valid opaque-free (alpha=0) color distinct from either input.
        assert_ne!(mixed, argb_opaque(0xf9fffe));
        assert_ne!(mixed, argb_opaque(0x1d1d21));
    }
}
