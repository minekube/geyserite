//! Instrument types for goat horns
//!
//! Ported from: org/geysermc/geyser/inventory/item/GeyserInstrument.java

use geyserite_protocol_java::data::{Instrument, InstrumentHolder, Sound};

use crate::registry::java::reader::Context;
use crate::registry::java::{JavaRegistries, JavaRegistryProvider};
use crate::util::nbt_map::NbtMapExt;
use crate::util::sound::read_sound_event;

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

/// An instrument of the server
#[derive(Debug, Clone, PartialEq)]
pub struct GeyserInstrument {
    pub sound_event: Option<String>,
    /// How far away the sound can be heard
    pub range: f32,
    /// A component in JSON
    pub description: String,
    /// `None` if Bedrock doesn't have this instrument
    pub bedrock_instrument: Option<BedrockInstrument>,
}

impl GeyserInstrument {
    /// The ID on Bedrock, or -1 if it doesn't have the instrument
    pub fn bedrock_id(&self) -> i32 {
        self.bedrock_instrument.map_or(-1, |instrument| instrument.bedrock_id())
    }

    pub fn read(context: &Context) -> Result<Self, String> {
        let data = context.data_as_map()?;
        let name = format!("instrument {}", context.key.unwrap_or("without a key"));
        Ok(Self {
            sound_event: read_sound_event(data, &name),
            range: data.number("range").unwrap_or_default() as f32,
            description: context.parse_description()?,
            bedrock_instrument: context.key.and_then(BedrockInstrument::from_java_identifier),
        })
    }

    /// The instrument of an item, `None` if the server doesn't have it in its registry
    pub fn from_component(registries: &JavaRegistryProvider, component: &InstrumentHolder) -> Option<Self> {
        match component {
            InstrumentHolder::RegistryId(id) => {
                registries.registry(JavaRegistries::INSTRUMENT).get(*id).cloned()
            }
            InstrumentHolder::Custom(instrument) => Some(Self::from_custom(instrument)),
        }
    }

    /// Ported from: `GeyserInstrument.Wrapper`
    fn from_custom(instrument: &Instrument) -> Self {
        let bedrock_instrument = match &instrument.sound_event {
            Sound::Builtin(_) => {
                instrument.sound_event.builtin_name().and_then(BedrockInstrument::from_java_identifier)
            }
            // Probably custom
            Sound::Custom { .. } => None,
        };
        Self {
            sound_event: Some(instrument.sound_event.name().to_string()),
            range: instrument.range,
            description: instrument.description.clone(),
            bedrock_instrument,
        }
    }

    /// The ID of an instrument of Bedrock in the registry of the server, or -1
    pub fn bedrock_id_to_java(registries: &JavaRegistryProvider, bedrock_id: i32) -> i32 {
        let Some(bedrock) = BedrockInstrument::from_bedrock_id(bedrock_id) else { return -1 };
        let mut instruments = registries.registry(JavaRegistries::INSTRUMENT).entries();
        let found = instruments.find(|(_, _, instrument)| instrument.bedrock_instrument == Some(bedrock));
        found.map_or(-1, |(id, ..)| id)
    }
}

#[cfg(test)]
mod tests {
    use nbtx::Value;

    use super::*;
    use crate::session::cache::registry::JavaRegistryTagCache;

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

    /// The registry has its own order: a horn of the server, dream and ponder
    fn registries() -> JavaRegistryProvider {
        let text = |text: &str| Value::String(text.to_string());
        let custom = [
            ("sound_event", text("modpack:horn")),
            ("range", Value::Float(32.0)),
            ("description", text("Horn")),
        ];
        let custom = custom.map(|(key, value)| (key.to_string(), value)).into();
        let cache = JavaRegistryTagCache::default();
        cache.set_for_test(&[(
            JavaRegistries::INSTRUMENT.name,
            &[
                ("modpack:horn", Some(Value::Compound(custom))),
                ("minecraft:dream_goat_horn", None),
                ("minecraft:ponder_goat_horn", None),
            ],
        )]);
        cache.get()
    }

    #[test]
    fn instruments_come_from_the_registry_of_the_server() {
        let registries = registries();
        let instrument = |id| GeyserInstrument::from_component(&registries, &InstrumentHolder::RegistryId(id));
        let custom = instrument(0).unwrap();
        assert_eq!((custom.sound_event.as_deref(), custom.range), (Some("modpack:horn"), 32.0));
        assert_eq!((custom.description.as_str(), custom.bedrock_id()), (r#""Horn""#, -1));
        // The server leaves out what Java knows
        let ponder = instrument(2).unwrap();
        assert_eq!(ponder.sound_event.as_deref(), Some("minecraft:item.goat_horn.sound.0"));
        assert_eq!((ponder.range, ponder.bedrock_id()), (256.0, 0));
        assert_eq!(instrument(3), None);
    }

    #[test]
    fn instruments_can_be_in_the_item() {
        let custom = |sound_event| {
            let instrument = Instrument {
                sound_event,
                use_duration: 0.0,
                range: 16.0,
                durability_damage: 0,
                description: r#"{"text":"Custom Horn"}"#.to_string(),
            };
            GeyserInstrument::from_component(&registries(), &InstrumentHolder::Custom(instrument)).unwrap()
        };
        let builtin = custom(Sound::Builtin(589));
        assert_eq!(builtin.sound_event.as_deref(), Some("item.goat_horn.sound.0"));
        // This is the key of a sound and not the one of an instrument
        assert_eq!((builtin.range, builtin.bedrock_instrument), (16.0, None));
        let own = custom(Sound::Custom { name: "modpack:my_horn".to_string(), range: None });
        assert_eq!((own.sound_event.as_deref(), own.bedrock_id()), (Some("modpack:my_horn"), -1));
        assert_eq!(own.description, r#"{"text":"Custom Horn"}"#);
    }

    #[test]
    fn bedrock_ids_are_ids_of_the_registry_again() {
        let to_java = |id| GeyserInstrument::bedrock_id_to_java(&registries(), id);
        assert_eq!((to_java(0), to_java(7)), (2, 1));
        // Unknown on the server or on Bedrock
        assert_eq!((to_java(1), to_java(99), to_java(-1)), (-1, -1, -1));
    }
}
