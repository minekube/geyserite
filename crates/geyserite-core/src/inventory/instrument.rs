//! Instrument types for goat horns
//!
//! Ported from: org/geysermc/geyser/inventory/item/GeyserInstrument.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/item/GeyserInstrument.java
//!
//! Represents goat horn instrument types with Java/Bedrock mappings.

/// Bedrock instrument types (ordered by network ID)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum BedrockInstrument {
    Ponder = 0,
    Sing = 1,
    Seek = 2,
    Feel = 3,
    Admire = 4,
    Call = 5,
    Yearn = 6,
    Dream = 7,
}

impl BedrockInstrument {
    /// All values in network ID order
    pub const VALUES: [BedrockInstrument; 8] = [
        BedrockInstrument::Ponder,
        BedrockInstrument::Sing,
        BedrockInstrument::Seek,
        BedrockInstrument::Feel,
        BedrockInstrument::Admire,
        BedrockInstrument::Call,
        BedrockInstrument::Yearn,
        BedrockInstrument::Dream,
    ];

    /// Get instrument from Bedrock network ID
    pub fn from_bedrock_id(id: i32) -> Option<Self> {
        if id >= 0 && (id as usize) < Self::VALUES.len() {
            Some(Self::VALUES[id as usize])
        } else {
            None
        }
    }

    /// Get Bedrock network ID
    pub fn bedrock_id(&self) -> i32 {
        *self as i32
    }

    /// Get Java identifier (minecraft:X_goat_horn)
    pub fn java_identifier(&self) -> &'static str {
        match self {
            BedrockInstrument::Ponder => "minecraft:ponder_goat_horn",
            BedrockInstrument::Sing => "minecraft:sing_goat_horn",
            BedrockInstrument::Seek => "minecraft:seek_goat_horn",
            BedrockInstrument::Feel => "minecraft:feel_goat_horn",
            BedrockInstrument::Admire => "minecraft:admire_goat_horn",
            BedrockInstrument::Call => "minecraft:call_goat_horn",
            BedrockInstrument::Yearn => "minecraft:yearn_goat_horn",
            BedrockInstrument::Dream => "minecraft:dream_goat_horn",
        }
    }

    /// Get instrument from Java identifier
    pub fn from_java_identifier(identifier: &str) -> Option<Self> {
        // Handle both with and without minecraft: prefix
        let clean = identifier
            .strip_prefix("minecraft:")
            .unwrap_or(identifier);
        
        match clean {
            "ponder_goat_horn" => Some(BedrockInstrument::Ponder),
            "sing_goat_horn" => Some(BedrockInstrument::Sing),
            "seek_goat_horn" => Some(BedrockInstrument::Seek),
            "feel_goat_horn" => Some(BedrockInstrument::Feel),
            "admire_goat_horn" => Some(BedrockInstrument::Admire),
            "call_goat_horn" => Some(BedrockInstrument::Call),
            "yearn_goat_horn" => Some(BedrockInstrument::Yearn),
            "dream_goat_horn" => Some(BedrockInstrument::Dream),
            _ => None,
        }
    }
}

/// Geyser instrument data
#[derive(Debug, Clone)]
pub struct GeyserInstrument {
    /// Sound event identifier
    pub sound_event: String,
    /// Range the sound can be heard
    pub range: f32,
    /// Description text (Bedrock format)
    pub description: String,
    /// Bedrock instrument mapping (if applicable)
    pub bedrock_instrument: Option<BedrockInstrument>,
}

impl GeyserInstrument {
    /// Create a new instrument
    pub fn new(
        sound_event: impl Into<String>,
        range: f32,
        description: impl Into<String>,
        bedrock_instrument: Option<BedrockInstrument>,
    ) -> Self {
        Self {
            sound_event: sound_event.into(),
            range,
            description: description.into(),
            bedrock_instrument,
        }
    }

    /// Get Bedrock ID (or -1 if no mapping)
    pub fn bedrock_id(&self) -> i32 {
        self.bedrock_instrument
            .map(|i| i.bedrock_id())
            .unwrap_or(-1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bedrock_instrument() {
        assert_eq!(BedrockInstrument::from_bedrock_id(0), Some(BedrockInstrument::Ponder));
        assert_eq!(BedrockInstrument::from_bedrock_id(7), Some(BedrockInstrument::Dream));
        assert_eq!(BedrockInstrument::from_bedrock_id(8), None);
    }

    #[test]
    fn test_java_identifier() {
        assert_eq!(
            BedrockInstrument::from_java_identifier("minecraft:ponder_goat_horn"),
            Some(BedrockInstrument::Ponder)
        );
        assert_eq!(
            BedrockInstrument::from_java_identifier("dream_goat_horn"),
            Some(BedrockInstrument::Dream)
        );
    }

    #[test]
    fn test_geyser_instrument() {
        let instrument = GeyserInstrument::new(
            "minecraft:entity.goat.horn",
            256.0,
            "Ponder Goat Horn",
            Some(BedrockInstrument::Ponder),
        );
        assert_eq!(instrument.bedrock_id(), 0);
    }
}
