//! Sign block entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/SignBlockEntityTranslator.java
//! Ported from: org/geysermc/geyser/translator/level/block/entity/HangingSignBlockEntityTranslator.java

use std::collections::HashMap;

use super::{BlockEntityNbtBuilder, BlockEntityTranslator, NbtValue};
use crate::translator::text::{convert_nbt_tag_raw, COLOR_ESCAPE};
use crate::util::get_character_width;

/// Translator for sign block entities
pub struct SignBlockEntityTranslator {
    /// The width of the text that fits on the sign
    pub width_max: i32,
}

impl BlockEntityTranslator for SignBlockEntityTranslator {
    fn translate_tag(
        &self,
        java_nbt: Option<&nbtx::Value>,
        _block_state: i32,
        builder: &mut BlockEntityNbtBuilder,
    ) {
        let Some(nbtx::Value::Compound(tag)) = java_nbt else { return };
        for (java, bedrock) in [("front_text", "FrontText"), ("back_text", "BackText")] {
            let side = match tag.get(java) {
                Some(nbtx::Value::Compound(side)) => side,
                _ => &HashMap::new(),
            };
            let side = self.translate_side(side, &builder.locale);
            builder.put_compound(bedrock, side);
        }
        builder.put_bool("IsWaxed", is_true(tag.get("is_waxed")));
    }
}

impl SignBlockEntityTranslator {
    fn translate_side(&self, side: &HashMap<String, nbtx::Value>, locale: &str) -> Vec<(String, NbtValue)> {
        let lines = match side.get("messages") {
            Some(nbtx::Value::List(lines)) => lines.as_slice(),
            _ => &[],
        };
        let lines: Vec<String> = lines
            .iter()
            .map(|line| fitting_text(&convert_nbt_tag_raw(line, locale), self.width_max))
            .collect();
        // Extra newlines make editing difficult: the cursor starts at the bottom, which can easily
        // go over the screen
        let text = lines.join("\n").trim_end_matches('\n').to_string();

        let mut fields = vec![("Text".to_string(), NbtValue::String(text))];
        // Java Edition 1.14 added the ability to change the text color of the whole sign using dye
        if let Some(nbtx::Value::String(color)) = side.get("color") {
            fields.push(("SignTextColor".to_string(), NbtValue::Int(bedrock_sign_color(color))));
        }
        let glowing = is_true(side.get("has_glowing_text"));
        fields.push(("IgnoreLighting".to_string(), NbtValue::Byte(glowing.into())));
        fields
    }
}

fn is_true(value: Option<&nbtx::Value>) -> bool {
    matches!(value, Some(nbtx::Value::Byte(value)) if *value != 0)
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
    use super::*;
    use crate::translator::level::block::entity::BlockEntityType;

    fn compound(fields: Vec<(&str, nbtx::Value)>) -> nbtx::Value {
        nbtx::Value::Compound(fields.into_iter().map(|(key, value)| (key.to_string(), value)).collect())
    }

    fn string(text: &str) -> nbtx::Value {
        nbtx::Value::String(text.to_string())
    }

    fn translate(tag: nbtx::Value, width_max: i32) -> HashMap<String, nbtx::Value> {
        let mut builder = BlockEntityNbtBuilder::new(BlockEntityType::Sign, 0, 0, 0);
        SignBlockEntityTranslator { width_max }.translate_tag(Some(&tag), 0, &mut builder);
        let nbtx::Value::Compound(tag) = builder.to_nbt_value() else { unreachable!() };
        tag
    }

    #[test]
    fn a_sign_has_two_sides() {
        let red = compound(vec![("text", string("red")), ("color", string("red"))]);
        let front = compound(vec![
            ("messages", nbtx::Value::List(vec![string("Hello"), red, string(""), string("")])),
            ("color", string("blue")),
            ("has_glowing_text", nbtx::Value::Byte(1)),
        ]);
        let tag = translate(compound(vec![("front_text", front), ("is_waxed", nbtx::Value::Byte(1))]), 90);
        let front = compound(vec![
            ("Text", string("Hello\n§cred")),
            ("SignTextColor", nbtx::Value::Int(3949738 | (255 << 24))),
            ("IgnoreLighting", nbtx::Value::Byte(1)),
        ]);
        let back = compound(vec![("Text", string("")), ("IgnoreLighting", nbtx::Value::Byte(0))]);
        assert_eq!(tag["FrontText"], front);
        assert_eq!(tag["BackText"], back);
        assert_eq!(tag["IsWaxed"], nbtx::Value::Byte(1));
    }

    #[test]
    fn text_that_does_not_fit_is_hidden() {
        let line = "a".repeat(20);
        assert_eq!(fitting_text(&line, 90), "a".repeat(14));
        assert_eq!(fitting_text(&line, 60), "a".repeat(9));
        assert_eq!(fitting_text("§cab", 13), "§cab");
    }
}
