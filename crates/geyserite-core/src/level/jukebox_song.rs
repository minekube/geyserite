//! Jukebox song data
//!
//! Ported from: org/geysermc/geyser/level/JukeboxSong.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/JukeboxSong.java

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

    // TODO: Port read() method when RegistryEntryContext and SoundUtils::read_sound_event are available
    // public static JukeboxSong read(RegistryEntryContext context) in Java
}
