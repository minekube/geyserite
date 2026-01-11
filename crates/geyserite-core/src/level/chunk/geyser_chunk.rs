//! Geyser chunk
//!
//! Ported from: org/geysermc/geyser/level/chunk/GeyserChunk.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/chunk/GeyserChunk.java

use super::GeyserChunkSection;

/// Geyser chunk
///
/// Ported from: org/geysermc/geyser/level/chunk/GeyserChunk.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/chunk/GeyserChunk.java
pub struct GeyserChunk {
    sections: Vec<Option<GeyserChunkSection>>,
}

impl GeyserChunk {
    pub fn new(section_count: usize) -> Self {
        Self {
            sections: vec![None; section_count],
        }
    }

    pub fn get_section(&self, y: usize) -> Option<&GeyserChunkSection> {
        self.sections.get(y).and_then(|s| s.as_ref())
    }

    pub fn set_section(&mut self, y: usize, section: GeyserChunkSection) {
        if y < self.sections.len() {
            self.sections[y] = Some(section);
        }
    }

    pub fn sections(&self) -> &[Option<GeyserChunkSection>] {
        &self.sections
    }
}
