//! Jukebox song data
//!
//! Ported from: org/geysermc/geyser/level/JukeboxSong.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/JukeboxSong.java

use crate::session::cache::registry::RegistryEntryContext;
use crate::util::sound::read_sound_event;

/// Represents a jukebox song with sound event and description
///
/// Ported from: org/geysermc/geyser/level/JukeboxSong.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/JukeboxSong.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JukeboxSong {
    /// The sound event identifier
    pub sound_event: String,
    /// The song description
    pub description: String,
}

impl JukeboxSong {
    /// Create a new jukebox song
    pub fn new(sound_event: String, description: String) -> Self {
        Self {
            sound_event,
            description,
        }
    }

    /// Read a JukeboxSong from registry entry context
    ///
    /// Parses the NBT data from a jukebox song registry entry to extract
    /// the sound event identifier and description.
    ///
    /// Ported from: JukeboxSong.read(RegistryEntryContext) in Java
    pub fn read(context: &RegistryEntryContext) -> Self {
        let data = context.data();
        let context_id = format!("jukebox song {}", context.id());
        let sound_event = read_sound_event(data, &context_id);
        let description = context.deserialize_description();

        Self::new(sound_event, description)
    }
}
