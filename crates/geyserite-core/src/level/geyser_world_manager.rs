//! Which blocks there are
//!
//! They come from the chunk cache, or from the Java server if it has the Erosion plugin. Then the
//! chunk cache is empty, so [`crate::session::cache::ChunkCache`] must not be asked directly.
//! A lookup may have to wait for the server, so no lock may be held that the packets of the server
//! need, or the handlers of extensions, which get the request before it is sent. If the lookup is
//! cancelled, it unwinds the stack until [`erosion::run`].
//!
//! Ported from: org/geysermc/geyser/level/GeyserWorldManager.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/GeyserWorldManager.java
//! Ported from: org/geysermc/geyser/level/WorldManager.java

use crate::level::block::types::BlockState;
use crate::level::physics::BlockPositionIterator;
use crate::session::GeyserSession;

#[cfg(doc)]
use crate::erosion;

impl GeyserSession {
    /// The Java block state at a position, or air if the chunk isn't loaded
    pub fn get_block_at(&self, x: i32, y: i32, z: i32) -> i32 {
        match self.erosion().active() {
            Some(erosion) => erosion.block_at(self, (x, y, z)),
            None => self.chunk_cache().read().get_block_at(x, y, z),
        }
    }

    pub fn block_at(&self, (x, y, z): (i32, i32, i32)) -> BlockState {
        BlockState::from_java_id(self.get_block_at(x, y, z))
    }

    /// Like [`Self::get_block_at`], but doesn't wait: `then` is called with the block
    pub fn get_block_at_async(
        &self,
        (x, y, z): (i32, i32, i32),
        then: impl FnOnce(&GeyserSession, i32) + Send + 'static,
    ) {
        match self.erosion().active() {
            Some(erosion) => erosion.block_at_async(self, (x, y, z), Box::new(then)),
            None => then(self, self.get_block_at(x, y, z)),
        }
    }

    /// The blocks of a box in the order of the iterator, which is at its start again afterwards
    pub fn get_blocks_at(&self, blocks: &mut BlockPositionIterator) -> Vec<i32> {
        blocks.reset();
        if let Some(erosion) = self.erosion().active() {
            return erosion.blocks_at(self, blocks);
        }
        let chunks = self.chunk_cache().read();
        let mut states = Vec::with_capacity(blocks.max_iterations() as usize);
        while blocks.has_next() {
            states.push(chunks.get_block_at(blocks.x(), blocks.y(), blocks.z()));
            blocks.next();
        }
        blocks.reset();
        states
    }
}
