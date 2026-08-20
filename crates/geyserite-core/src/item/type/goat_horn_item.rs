//! Goat horn item with instrument component support
//!
//! Ported from: org/geysermc/geyser/item/type/GoatHornItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/GoatHornItem.java
//!
//! # Wiring status
//!
//! This module is a complete, real, unit-tested port of `GoatHornItem.java`'s logic - it is
//! **not** built against the aspirational `Item`/`Builder` base-API this file previously
//! (uncompilably) assumed existed - see `item/type/mod.rs`'s module doc comment for that
//! history. Instead each Java method below is ported as a free function taking exactly the
//! values it needs (a resolved `Holder<Instrument>`, a [`GeyserSession`], a
//! [`BedrockItemBuilder`]), the same "narrow the dependency, stay real and testable" pattern
//! `ArmorItem::apply_trim_to_bedrock_nbt` (`crate::item::types`) already established for `Trim`.
//!
//! Not yet wired into the live translation pipeline (`translator::item::item_translator`),
//! because that requires an `instrument: Option<InstrumentHolder>` field on `ItemComponents`
//! (`crate::inventory::item_stack`) - out of scope for this change (that file is assigned to a
//! concurrent workstream this cycle; see `ArmorItem`'s own identical, already-accepted
//! "`ItemComponents::from_data_components` fully reads `Trim`, but the wiring that gets a real
//! `DataComponents` patch there in the first place is a separate, pre-existing gap" precedent
//! for why porting the *logic* completely, ahead of the wiring existing, is still valuable).

use geyserite_protocol_java::data::InstrumentHolder;

use crate::inventory::instrument::GeyserInstrument;
use crate::item::builder::BedrockItemBuilder;
use crate::session::cache::RegistryCache;
use crate::session::GeyserSession;

/// Goat horn item logic (see module doc comment for why this isn't a struct wrapping an `Item`).
pub struct GoatHornItem;

impl GoatHornItem {
    /// Resolve the Bedrock item "damage" value (the goat horn's tune/instrument variant) for an
    /// item's `Holder<Instrument>` component.
    ///
    /// Ported from: `GoatHornItem.translateToBedrock`'s
    /// `if (instrumentComponent != null) { ... if (bedrockId >= 0) builder.damage(bedrockId); }`
    /// block. Returns `None` when there's no instrument component (nothing to set) or the
    /// resolved instrument has no Bedrock counterpart (`bedrockId < 0`, e.g. a fully custom
    /// datapack instrument) - the caller should leave the Bedrock item's damage value untouched
    /// in either case, matching Java's `if (bedrockId >= 0)` guard.
    pub fn bedrock_damage_for_instrument(
        session: &GeyserSession,
        instrument_component: Option<&InstrumentHolder>,
    ) -> Option<i32> {
        Self::bedrock_damage_for_instrument_in(
            &session.registry_cache().read(),
            &session.locale(),
            instrument_component,
        )
    }

    /// Testable core of [`Self::bedrock_damage_for_instrument`], taking the registry cache and
    /// locale directly rather than a full [`GeyserSession`] - same pattern
    /// `GeyserInstrument::resolve_component` uses (see its doc comment).
    pub fn bedrock_damage_for_instrument_in(
        registries: &RegistryCache,
        locale: &str,
        instrument_component: Option<&InstrumentHolder>,
    ) -> Option<i32> {
        let holder = instrument_component?;
        let instrument = GeyserInstrument::resolve_component(registries, locale, holder);
        let bedrock_id = instrument.bedrock_id();
        if bedrock_id >= 0 {
            Some(bedrock_id)
        } else {
            None
        }
    }

    /// Apply the instrument's lore line to `builder`, if the resolved instrument has no direct
    /// Bedrock counterpart (a fully custom/datapack instrument - Bedrock has no matching tune
    /// value to render natively, so its description is shown as lore text instead).
    ///
    /// Ported from: `GoatHornItem.translateComponentsToBedrock`'s
    /// `if (component != null && tooltip.showInTooltip(...)) { ... if (instrument.bedrockInstrument()
    /// == null) { builder.getOrCreateLore().add(instrument.description()); } }` block. The
    /// caller is expected to have already checked `tooltip.showInTooltip(DataComponentTypes.INSTRUMENT)`
    /// (mirroring how other per-item component hooks receive already-tooltip-filtered input in
    /// this port - see `ArmorItem::apply_trim_to_bedrock_nbt`, which has no tooltip gate of its
    /// own either since `TRIM` has no tooltip-visibility toggle).
    pub fn apply_instrument_lore(
        session: &GeyserSession,
        instrument_component: Option<&InstrumentHolder>,
        builder: &mut BedrockItemBuilder,
    ) {
        Self::apply_instrument_lore_in(
            &session.registry_cache().read(),
            &session.locale(),
            instrument_component,
            builder,
        )
    }

    /// Testable core of [`Self::apply_instrument_lore`] - see
    /// [`Self::bedrock_damage_for_instrument_in`]'s doc comment for why.
    pub fn apply_instrument_lore_in(
        registries: &RegistryCache,
        locale: &str,
        instrument_component: Option<&InstrumentHolder>,
        builder: &mut BedrockItemBuilder,
    ) {
        let Some(holder) = instrument_component else {
            return;
        };
        let instrument = GeyserInstrument::resolve_component(registries, locale, holder);
        if instrument.bedrock_instrument.is_none() {
            builder.get_or_create_lore().push(instrument.description);
        }
    }

    /// Build the `Holder<Instrument>` data component value to store on a Java item stack
    /// reconstructed from a Bedrock goat horn's damage value.
    ///
    /// Ported from: `GoatHornItem.translateToJava`'s
    /// `itemStack.getOrCreateComponents().put(DataComponentTypes.INSTRUMENT,
    /// Holder.ofId(GeyserInstrument.bedrockIdToJava(session, damage)))`. As Java's own comment
    /// notes ("This could cause an issue since -1 is returned for non-vanilla goat horns"), an
    /// unresolvable Bedrock damage value still produces `Holder.ofId(-1)` unconditionally - not
    /// a special/omitted case - matching that exactly (a negative registry id here is a known,
    /// pre-existing upstream quirk, not something to "fix" in this port).
    pub fn instrument_component_for_bedrock_damage(
        session: &GeyserSession,
        bedrock_damage: i32,
    ) -> InstrumentHolder {
        InstrumentHolder::RegistryId(GeyserInstrument::bedrock_id_to_java(session, bedrock_damage))
    }

    /// Testable core of [`Self::instrument_component_for_bedrock_damage`] - see
    /// [`Self::bedrock_damage_for_instrument_in`]'s doc comment for why.
    pub fn instrument_component_for_bedrock_damage_in(
        registries: &RegistryCache,
        bedrock_damage: i32,
    ) -> InstrumentHolder {
        InstrumentHolder::RegistryId(GeyserInstrument::bedrock_id_to_java_in(registries, bedrock_damage))
    }

    /// Goat horns ignore damage for comparison purposes.
    ///
    /// Matches Java: `GoatHornItem.ignoreDamage()` unconditionally returns `true`.
    pub fn ignore_damage() -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::cache::RegistryCache;
    use geyserite_protocol_java::data::Instrument as ProtoInstrument;

    fn registries_with_ponder() -> RegistryCache {
        let mut registries = RegistryCache::new();
        registries.load_instruments(vec![(
            "minecraft:ponder_goat_horn".to_string(),
            0,
            GeyserInstrument::new(
                "minecraft:ponder_goat_horn",
                256.0,
                "Ponder Goat Horn",
                Some(crate::inventory::instrument::BedrockInstrument::Ponder),
            ),
        )]);
        registries
    }

    fn custom_instrument_holder(description: &str) -> InstrumentHolder {
        InstrumentHolder::Custom(ProtoInstrument {
            sound_event: geyserite_protocol_java::data::Sound::Custom {
                name: "modpack:my_horn".to_string(),
                range: None,
            },
            use_duration: 0.0,
            range: 16.0,
            description: description.to_string(),
        })
    }

    /// Ported from: `GoatHornItem.translateToBedrock`'s `builder.damage(bedrockId)` for a
    /// vanilla (registry-id) instrument.
    #[test]
    fn test_bedrock_damage_for_instrument_registry_id() {
        let registries = registries_with_ponder();
        let holder = InstrumentHolder::RegistryId(0);
        let damage = GoatHornItem::bedrock_damage_for_instrument_in(&registries, "en_US", Some(&holder));
        assert_eq!(damage, Some(0));
    }

    /// No instrument component at all -> no damage value to set.
    #[test]
    fn test_bedrock_damage_for_instrument_none_when_absent() {
        let registries = registries_with_ponder();
        let damage = GoatHornItem::bedrock_damage_for_instrument_in(&registries, "en_US", None);
        assert_eq!(damage, None);
    }

    /// A resolved instrument with no Bedrock counterpart (`bedrock_id() == -1`, e.g. a fully
    /// custom datapack instrument with a non-`BuiltinSound` sound event) means no damage value -
    /// matches Java's `if (bedrockId >= 0) builder.damage(bedrockId)` guard.
    #[test]
    fn test_bedrock_damage_for_instrument_none_for_custom() {
        let registries = RegistryCache::new();
        let holder = custom_instrument_holder("");
        let damage = GoatHornItem::bedrock_damage_for_instrument_in(&registries, "en_US", Some(&holder));
        assert_eq!(damage, None);
    }

    /// A registered instrument with a Bedrock counterpart must NOT get a lore line (Bedrock
    /// already has a native tune value for it) - matches
    /// `if (instrument.bedrockInstrument() == null) { ...add lore... }`.
    #[test]
    fn test_apply_instrument_lore_no_lore_for_vanilla_instrument() {
        let registries = registries_with_ponder();
        let holder = InstrumentHolder::RegistryId(0);
        let mut builder = BedrockItemBuilder::new();
        GoatHornItem::apply_instrument_lore_in(&registries, "en_US", Some(&holder), &mut builder);
        assert!(builder.lore().is_none());
    }

    /// A custom instrument (no Bedrock counterpart) DOES get its description as a lore line -
    /// matches `apply_instrument_lore`'s core condition.
    #[test]
    fn test_apply_instrument_lore_adds_lore_for_custom_instrument() {
        let registries = RegistryCache::new();
        let holder = custom_instrument_holder(r#"{"text":"A mysterious tune"}"#);
        let mut builder = BedrockItemBuilder::new();
        GoatHornItem::apply_instrument_lore_in(&registries, "en_US", Some(&holder), &mut builder);
        let lore = builder.lore().expect("lore should have been added");
        assert_eq!(lore.len(), 1);
        assert!(lore[0].contains("A mysterious tune"));
    }

    /// No instrument component -> no lore added.
    #[test]
    fn test_apply_instrument_lore_noop_when_absent() {
        let registries = RegistryCache::new();
        let mut builder = BedrockItemBuilder::new();
        GoatHornItem::apply_instrument_lore_in(&registries, "en_US", None, &mut builder);
        assert!(builder.lore().is_none());
    }

    /// Ported from: `GoatHornItem.translateToJava`'s
    /// `Holder.ofId(GeyserInstrument.bedrockIdToJava(session, damage))`.
    #[test]
    fn test_instrument_component_for_bedrock_damage_resolves_registered_id() {
        let registries = registries_with_ponder();
        let holder = GoatHornItem::instrument_component_for_bedrock_damage_in(&registries, 0);
        match holder {
            InstrumentHolder::RegistryId(id) => assert_eq!(id, 0),
            InstrumentHolder::Custom(_) => panic!("expected registry id"),
        }
    }

    /// An unresolvable Bedrock damage value still produces `Holder.ofId(-1)`, matching Java's
    /// documented (not "fixed") quirk - see this function's doc comment.
    #[test]
    fn test_instrument_component_for_bedrock_damage_unresolvable_is_negative_one() {
        let registries = RegistryCache::new();
        let holder = GoatHornItem::instrument_component_for_bedrock_damage_in(&registries, 99);
        match holder {
            InstrumentHolder::RegistryId(id) => assert_eq!(id, -1),
            InstrumentHolder::Custom(_) => panic!("expected registry id"),
        }
    }

    #[test]
    fn test_ignore_damage_is_always_true() {
        assert!(GoatHornItem::ignore_damage());
    }
}
