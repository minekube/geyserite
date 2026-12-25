//! Instrument types for goat horns
//!
//! Ported from: org/geysermc/geyser/inventory/item/GeyserInstrument.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/item/GeyserInstrument.java
//!
//! Represents goat horn instrument types with Java/Bedrock mappings.

use geyserite_protocol_java::data::{Instrument as ProtoInstrument, InstrumentHolder};

use crate::session::cache::registry::RegistryEntryContext;
use crate::session::cache::RegistryCache;
use crate::session::GeyserSession;
use crate::translator::text::convert_message_for_tooltip;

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

    /// Read a `minecraft:instrument` registry entry.
    ///
    /// Ported from: `GeyserInstrument.read(RegistryEntryContext)`.
    pub fn read(context: &RegistryEntryContext) -> Self {
        let data = context.data();
        let sound_event = crate::util::sound::read_sound_event(
            data,
            &format!("instrument {}", context.id()),
        );
        let range = match data {
            nbtx::Value::Compound(map) => match map.get("range") {
                Some(nbtx::Value::Float(f)) => *f,
                _ => 0.0,
            },
            _ => 0.0,
        };
        let bedrock_instrument = BedrockInstrument::from_java_identifier(context.id());
        Self::new(sound_event, range, context.deserialize_description(), bedrock_instrument)
    }

    /// Resolve a `Holder<Instrument>` data component value (from an item stack's
    /// `DataComponentTypes.INSTRUMENT` component) into a [`GeyserInstrument`].
    ///
    /// Ported from: `GeyserInstrument.fromComponent(GeyserSession, Holder<Instrument>)`.
    ///
    /// - `Holder.isId()` (registry reference): looks up the `minecraft:instrument` registry
    ///   cache by network ID (matches Java's `session.getRegistryCache().registry(...).byId(...)`).
    ///   Falls back to a stub instrument (empty sound event, `bedrock_instrument: None`) if the
    ///   id isn't in the cache - Java's `JavaRegistry.byId` would return `null` here too, which
    ///   every real call site (`GoatHornItem`) null-checks before use; since this port models
    ///   `fromComponent` as an infallible owned-value return rather than `@Nullable`, the same
    ///   "unresolvable" outcome is instead a value with `bedrock_id() == -1` and an empty/absent
    ///   description, which produces the same observable behavior downstream (`bedrockId >= 0`
    ///   checks fail; a tooltip-lore fallback would show empty text rather than none - a known,
    ///   narrow divergence for the "id present in the patch but not in a loaded registry" edge
    ///   case, not expected in real gameplay since the server always sends the registry before
    ///   any item referencing it).
    /// - `Holder.isCustom()` (inline data): matches Java's `Wrapper` record - wraps the inline
    ///   [`ProtoInstrument`] value directly, computing `description()`/`bedrock_instrument()` on
    ///   the fly (see [`Self::from_custom`]).
    pub fn from_component(session: &GeyserSession, holder: &InstrumentHolder) -> Self {
        Self::resolve_component(&session.registry_cache().read(), &session.locale(), holder)
    }

    /// Testable core of [`Self::from_component`], taking the registry cache and locale directly
    /// rather than a full [`GeyserSession`] - same "narrow the dependency for testability"
    /// pattern `ArmorItem::apply_trim_to_bedrock_nbt` (`crate::item::types`) uses for
    /// [`RegistryCache`], since building a full `GeyserSession` in a unit test isn't practical.
    pub fn resolve_component(
        registries: &RegistryCache,
        locale: &str,
        holder: &InstrumentHolder,
    ) -> Self {
        match holder {
            InstrumentHolder::Custom(instrument) => Self::from_custom(instrument, locale),
            InstrumentHolder::RegistryId(id) => registries
                .instrument_by_id(*id)
                .cloned()
                .unwrap_or_else(|| Self::new(String::new(), 0.0, String::new(), None)),
        }
    }

    /// Build a [`GeyserInstrument`] from inline (`Holder.isCustom()`) instrument data.
    ///
    /// Ported from: `GeyserInstrument.Wrapper` record (`instrument()`/`locale()` fields;
    /// `soundEvent()`/`range()`/`description()`/`bedrockInstrument()` methods).
    fn from_custom(instrument: &ProtoInstrument, locale: &str) -> Self {
        // Wrapper.description(): `MessageTranslator.convertMessageForTooltip(instrument.description(), locale)`
        // - note this is the *tooltip* variant (leading reset + gray), unlike the registry-backed
        // `read()` path above (`context.deserializeDescription()`, no gray) - this asymmetry is
        // in the Java source itself, not something to "fix" here.
        let description = convert_message_for_tooltip(&instrument.description, locale);

        // Wrapper.bedrockInstrument(): only resolvable if the inline instrument's own sound
        // event is itself a `BuiltinSound` (a registered game sound, not a fully custom one).
        // `builtin_name` resolves MCProtocolLib's ordinal through the exact pinned table before
        // comparing the resulting Java key, precisely as Java calls `getName()`.
        let bedrock_instrument = match &instrument.sound_event {
            geyserite_protocol_java::data::Sound::Builtin(_) => instrument
                .sound_event
                .builtin_name()
                .and_then(BedrockInstrument::from_java_identifier),
            geyserite_protocol_java::data::Sound::Custom { .. } => {
                // "Probably custom" (Java comment) - matches exactly: a fully custom sound name
                // never matches a vanilla goat horn's Bedrock instrument.
                None
            }
        };

        Self::new(instrument.sound_event.name(), instrument.range, description, bedrock_instrument)
    }

    /// Get the ID of the Java counterpart for the given Bedrock ID.
    ///
    /// Returns -1 if an invalid Bedrock ID was given, or there is no counterpart.
    ///
    /// Ported from: `GeyserInstrument.bedrockIdToJava(GeyserSession, int)`.
    pub fn bedrock_id_to_java(session: &GeyserSession, bedrock_id: i32) -> i32 {
        Self::bedrock_id_to_java_in(&session.registry_cache().read(), bedrock_id)
    }

    /// Testable core of [`Self::bedrock_id_to_java`], taking the registry cache directly - see
    /// [`Self::resolve_component`]'s doc comment for why.
    pub fn bedrock_id_to_java_in(registries: &RegistryCache, bedrock_id: i32) -> i32 {
        let Some(bedrock_instrument) = BedrockInstrument::from_bedrock_id(bedrock_id) else {
            return -1;
        };
        for i in 0..registries.instrument_count() as i32 {
            if let Some(instrument) = registries.instrument_by_id(i) {
                if instrument.bedrock_instrument == Some(bedrock_instrument) {
                    return i;
                }
            }
        }
        -1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geyserite_api::util::Identifier;
    use geyserite_protocol_java::packets::clientbound::RegistryEntry;
    use std::collections::HashMap;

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

    /// Exercises the live `minecraft:instrument` registry reader, then the
    /// holder-ID translation path used by the goat-horn item translator.
    #[test]
    fn test_registry_instrument_read_and_holder_translation() {
        let mut fields = HashMap::new();
        fields.insert(
            "sound_event".to_string(),
            nbtx::Value::String("item.goat_horn.sound.0".to_string()),
        );
        fields.insert("range".to_string(), nbtx::Value::Float(256.0));
        let entry = RegistryEntry {
            id: "minecraft:ponder_goat_horn".to_string(),
            data: Some(nbtx::Value::Compound(fields)),
        };
        let key_ids: HashMap<Identifier, i32> = HashMap::new();
        let context = RegistryEntryContext::new(&entry, &key_ids, None);
        let parsed = GeyserInstrument::read(&context);

        assert_eq!(parsed.sound_event, "item.goat_horn.sound.0");
        assert_eq!(parsed.range, 256.0);
        assert_eq!(parsed.bedrock_instrument, Some(BedrockInstrument::Ponder));

        let mut registries = RegistryCache::new();
        registries.load_instruments(vec![(
            entry.id,
            0,
            parsed,
        )]);
        let translated = GeyserInstrument::resolve_component(
            &registries,
            "en_US",
            &InstrumentHolder::RegistryId(0),
        );
        assert_eq!(translated.bedrock_id(), BedrockInstrument::Ponder.bedrock_id());
        assert_eq!(translated.sound_event, "item.goat_horn.sound.0");
    }

    fn registries_with_two_instruments() -> RegistryCache {
        let mut registries = RegistryCache::new();
        registries.load_instruments(vec![
            (
                "minecraft:ponder_goat_horn".to_string(),
                0,
                GeyserInstrument::new(
                    "minecraft:ponder_goat_horn",
                    256.0,
                    "Ponder Goat Horn",
                    Some(BedrockInstrument::Ponder),
                ),
            ),
            (
                "minecraft:custom_horn".to_string(),
                1,
                GeyserInstrument::new("minecraft:custom", 128.0, "Custom Horn", None),
            ),
        ]);
        registries
    }

    /// `Holder.isId()`: resolves via the registry cache by network ID.
    ///
    /// Ported test scenario from: `GeyserInstrument.fromComponent`, the `component.isId()`
    /// branch.
    #[test]
    fn test_resolve_component_registry_id() {
        let registries = registries_with_two_instruments();
        let instrument = GeyserInstrument::resolve_component(
            &registries,
            "en_US",
            &InstrumentHolder::RegistryId(0),
        );
        assert_eq!(instrument.sound_event, "minecraft:ponder_goat_horn");
        assert_eq!(instrument.bedrock_id(), 0);
    }

    /// An id not present in the loaded registry falls back to a stub instrument
    /// (`bedrock_id() == -1`) rather than panicking - see [`GeyserInstrument::resolve_component`]'s
    /// doc comment for why this differs from Java's `@Nullable` return.
    #[test]
    fn test_resolve_component_unknown_registry_id_falls_back() {
        let registries = registries_with_two_instruments();
        let instrument = GeyserInstrument::resolve_component(
            &registries,
            "en_US",
            &InstrumentHolder::RegistryId(99),
        );
        assert_eq!(instrument.bedrock_id(), -1);
    }

    /// `Holder.isCustom()` with a `BuiltinSound` soundEvent: matches
    /// `GeyserInstrument.Wrapper.soundEvent()`/`range()`/`description()`. `bedrockInstrument()`
    /// is `None`: MCProtocolLib's resolved built-in key is a goat-horn sound
    /// (`item.goat_horn.sound.0`), not one of the instrument registry keys.
    #[test]
    fn test_resolve_component_custom() {
        use geyserite_protocol_java::data::Instrument as ProtoInstrument;

        let registries = RegistryCache::new();
        let proto = ProtoInstrument {
            sound_event: geyserite_protocol_java::data::Sound::Builtin(589),
            use_duration: 0.0,
            range: 32.0,
            durability_damage: 0,
            description: r#"{"text":"Custom Horn"}"#.to_string(),
        };
        let instrument = GeyserInstrument::resolve_component(
            &registries,
            "en_US",
            &InstrumentHolder::Custom(proto),
        );
        assert_eq!(instrument.range, 32.0);
        assert_eq!(instrument.bedrock_instrument, None);
        assert_eq!(instrument.sound_event, "item.goat_horn.sound.0");
        // convert_message_for_tooltip: leading reset + gray + converted text.
        assert!(instrument.description.starts_with("\u{00A7}r\u{00A7}7"));
        assert!(instrument.description.contains("Custom Horn"));
    }

    /// `Holder.isCustom()` with a fully custom sound name (not a `BuiltinSound`): matches Java's
    /// "Probably custom" fallback to `bedrockInstrument() == null`.
    #[test]
    fn test_resolve_component_custom_sound_name() {
        use geyserite_protocol_java::data::Instrument as ProtoInstrument;

        let registries = RegistryCache::new();
        let proto = ProtoInstrument {
            sound_event: geyserite_protocol_java::data::Sound::Custom {
                name: "modpack:my_horn".to_string(),
                range: None,
            },
            use_duration: 0.0,
            range: 16.0,
            durability_damage: 0,
            description: String::new(),
        };
        let instrument = GeyserInstrument::resolve_component(
            &registries,
            "en_US",
            &InstrumentHolder::Custom(proto),
        );
        assert_eq!(instrument.sound_event, "modpack:my_horn");
        assert_eq!(instrument.bedrock_instrument, None);
    }

    /// Ported from: `GeyserInstrument.bedrockIdToJava(GeyserSession, int)`.
    #[test]
    fn test_bedrock_id_to_java_in() {
        let registries = registries_with_two_instruments();
        // Ponder was registered at network id 0 with `BedrockInstrument::Ponder`.
        assert_eq!(GeyserInstrument::bedrock_id_to_java_in(&registries, 0), 0);
        // "custom_horn" has no `bedrock_instrument`, so no bedrock id maps to it.
        // An invalid Bedrock id (out of the 0..8 range) returns -1.
        assert_eq!(GeyserInstrument::bedrock_id_to_java_in(&registries, 99), -1);
        // A valid Bedrock id with no registered Java counterpart also returns -1
        // (e.g. Dream=7 was never loaded into the registry above).
        assert_eq!(GeyserInstrument::bedrock_id_to_java_in(&registries, 7), -1);
    }
}
