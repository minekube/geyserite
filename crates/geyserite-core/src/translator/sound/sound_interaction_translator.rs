//! Sound interaction translator
//!
//! Ported from: org/geysermc/geyser/translator/sound/SoundInteractionTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/sound/SoundInteractionTranslator.java

use crate::session::GeyserSession;

/// Handler for playing sounds when right-clicking various objects
///
/// Due to Minecraft: Bedrock Edition expecting interaction sounds to be played serverside
/// and Minecraft: Java Edition handling them clientside, this trait was created to handle
/// scenarios like that.
///
/// # Type Parameters
/// * `T` - The value type for the interaction
pub trait SoundInteractionTranslator<T>: Send + Sync {
    /// Handles the interaction when a player right-clicks a block
    ///
    /// # Arguments
    /// * `session` - The session interacting with the block
    /// * `position` - The position of the block (x, y, z)
    /// * `value` - The value
    ///
    /// Takes `&GeyserSession` (not `&mut`), matching every other translator in this codebase
    /// (e.g. `PacketTranslator::translate`) - `GeyserSession` uses interior mutability
    /// throughout (atomics, `RwLock`, etc.), so translators never hold an exclusive reference.
    fn translate(&self, session: &GeyserSession, position: (f32, f32, f32), value: T);
}
