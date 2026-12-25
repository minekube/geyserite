//! Songs that a jukebox can play
//!
//! Ported from: org/geysermc/geyser/level/JukeboxSong.java

use crate::registry::java::reader::Context;
use crate::util::sound::read_sound_event;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JukeboxSong {
    pub sound_event: Option<String>,
    /// A component in JSON
    pub description: String,
}

impl JukeboxSong {
    pub fn read(context: &Context) -> Result<Self, String> {
        let name = format!("jukebox song {}", context.key.unwrap_or("without a key"));
        Ok(Self {
            sound_event: read_sound_event(context.data_as_map()?, &name),
            description: context.parse_description()?,
        })
    }
}
