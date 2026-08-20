//! Sound translation for block interactions and events
//!
//! Ported from: org/geysermc/geyser/translator/sound/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/sound
//!
//! Note: SoundTranslator.java is a Java annotation used for reflection-based sound interaction discovery.
//! In Rust, we don't need this annotation - sound translators are registered directly in the registry.
//!
//! Ported from: org/geysermc/geyser/translator/sound/SoundTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/sound/SoundTranslator.java
//!
//! The Java annotation has these fields:
//! - blocks: identifier(s) that the placed block must contain (for BlockSoundInteractionTranslator)
//! - items: identifier(s) that the player's hand item must contain
//! - ignoreSneakingWhileHolding: whether interaction continues when player is holding something
//!
//! In Rust, these parameters are the [`SoundTranslatorConstraints`] struct, declared per-translator
//! in `block_sound_interaction_translator`'s registration list - see that module for the dispatch
//! mechanism (`BlockSoundInteractionTranslator.java`'s `handleBlockInteraction`) and `block/` for
//! the eight concrete translators.

pub mod block;
pub mod block_sound_interaction_translator;
pub mod sound_interaction_translator;

pub use block_sound_interaction_translator::{
    handle_block_interaction, BlockSoundInteractionTranslator, InteractionBlockState,
    SoundTranslatorConstraints,
};
pub use sound_interaction_translator::SoundInteractionTranslator;
