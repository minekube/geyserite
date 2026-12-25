//! Sign block entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/SignBlockEntityTranslator.java
//! Ported from: org/geysermc/geyser/translator/level/block/entity/HangingSignBlockEntityTranslator.java

use nbtx::Value;

use super::BlockEntityTranslator;
use crate::level::block::types::BlockState;
use crate::session::GeyserSession;
use crate::translator::text::{sign_text_from_nbt_tag, COLOR_ESCAPE};
use crate::util::get_character_width;
use crate::util::nbt_map::{Compound, NbtMapExt};

/// Translator for sign block entities
pub struct SignBlockEntityTranslator {
    /// The width of the text that fits on the sign
    pub width_max: i32,
}

impl BlockEntityTranslator for SignBlockEntityTranslator {
    fn translate_tag(
        &self,
        session: &GeyserSession,
        bedrock: &mut Compound,
        java: Option<&Compound>,
        _: BlockState,
    ) {
        let Some(java) = java else { return };
        let locale = session.locale();
        let empty = Compound::new();
        for (java_side, bedrock_side) in [("front_text", "FrontText"), ("back_text", "BackText")] {
            let side = java.compound(java_side).unwrap_or(&empty);
            let side = self.translate_side(side, &locale);
            bedrock.insert(bedrock_side.into(), Value::Compound(side));
        }
        bedrock.insert("IsWaxed".into(), is_true(java, "is_waxed"));
    }
}

impl SignBlockEntityTranslator {
    fn translate_side(&self, side: &Compound, locale: &str) -> Compound {
        let lines = side.get("messages").map_or_else(Vec::new, |lines| sign_text_from_nbt_tag(lines, locale));
        let lines: Vec<String> = lines.iter().map(|line| fitting_text(line, self.width_max)).collect();
        // Extra newlines make editing difficult: the cursor starts at the bottom, which can easily
        // go over the screen
        let text = lines.join("\n").trim_end_matches('\n').to_string();

        let mut result = Compound::from([
            ("Text".into(), Value::String(text)),
            ("IgnoreLighting".into(), is_true(side, "has_glowing_text")),
        ]);
        // Java Edition 1.14 added the ability to change the text color of the whole sign using dye
        if let Some(color) = side.string_or_none("color") {
            result.insert("SignTextColor".into(), Value::Int(bedrock_sign_color(color)));
        }
        result
    }
}

fn is_true(tag: &Compound, key: &str) -> Value {
    Value::Byte((tag.byte(key) != 0).into())
}

/// The start of a line that fits on the sign. Bedrock would move the rest to the next line, but
/// Java hides it.
fn fitting_text(line: &str, width_max: i32) -> String {
    let mut width = 0;
    let mut result = String::new();
    let mut previous_was_escape = false;
    for c in line.chars() {
        // Formats don't count
        if c == COLOR_ESCAPE {
            previous_was_escape = true;
        } else if previous_was_escape {
            previous_was_escape = false;
        } else {
            // Java measures UTF-16 code units
            width += get_character_width(c) * c.len_utf16() as i32;
        }
        if width >= width_max {
            break;
        }
        result.push(c);
    }
    result
}

/// The ARGB value of the dye color of a sign
fn bedrock_sign_color(java_color: &str) -> i32 {
    let color = match java_color {
        "white" => 16383998,
        "orange" => 16351261,
        "magenta" => 13061821,
        "light_blue" => 3847130,
        "yellow" => 16701501,
        "lime" => 8439583,
        "pink" => 15961002,
        "gray" => 4673362,
        "light_gray" => 10329495,
        "cyan" => 1481884,
        "purple" => 8991416,
        "blue" => 3949738,
        "brown" => 8606770,
        "green" => 6192150,
        "red" => 11546150,
        // The proper Java color is 1908001, but this does not render well with glow text.
        _ => 0,
    };
    color | (255 << 24)
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::*;

    #[tokio::test]
    async fn a_sign_has_two_sides() {
        let red = compound([("text", string("red")), ("color", string("red"))]);
        let front = compound([
            ("messages", Value::List(vec![string("Hello"), red, string(""), string("")])),
            ("color", string("blue")),
            ("has_glowing_text", Value::Byte(1)),
        ]);
        let java = map([("front_text", front), ("is_waxed", Value::Byte(1))]);
        let tag = translate("oak_sign", &[], Some(java)).await;
        let front = compound([
            ("Text", string("Hello\n§cred")),
            ("SignTextColor", Value::Int(3949738 | (255 << 24))),
            ("IgnoreLighting", Value::Byte(1)),
        ]);
        let back = compound([("Text", string("")), ("IgnoreLighting", Value::Byte(0))]);
        assert_eq!(tag["FrontText"], front);
        assert_eq!(tag["BackText"], back);
        assert_eq!(tag["IsWaxed"], Value::Byte(1));
    }

    #[test]
    fn text_that_does_not_fit_is_hidden() {
        let line = "a".repeat(20);
        assert_eq!(fitting_text(&line, 90), "a".repeat(14));
        assert_eq!(fitting_text(&line, 60), "a".repeat(9));
        assert_eq!(fitting_text("§cab", 13), "§cab");
    }
}
