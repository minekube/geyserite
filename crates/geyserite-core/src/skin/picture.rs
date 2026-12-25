//! The pixels of a skin or a cape, compressed for as long as nobody needs them
//!
//! No Java counterpart: Geyser keeps the pixels as they are.

use std::fmt;
use std::io::Read;
use std::sync::{Arc, LazyLock};

use flate2::read::{DeflateDecoder, DeflateEncoder};
use flate2::Compression;

use super::provider::image_size;
use crate::util::interner::Interner;

/// Equal pictures are there once. Many players have the same skin, or none that can be shown.
static PICTURES: LazyLock<Interner<[u8]>> = LazyLock::new(Interner::default);

/// See [`Interner::clean`]
pub(crate) fn clean_shared() {
    PICTURES.clean();
}

/// RGBA pixels. A skin has 16 KB of them, and up to 64 KB if it is from Bedrock, but most of them are
/// equal to those around. The client gets them once for each player who sees the skin, so they are
/// only unpacked for that.
#[derive(Clone, PartialEq, Eq)]
pub struct Picture {
    compressed: Arc<[u8]>,
    /// Of the pixels in bytes
    size: usize,
}

impl Picture {
    pub fn new(pixels: &[u8]) -> Self {
        let mut compressed = Vec::new();
        let mut encoder = DeflateEncoder::new(pixels, Compression::default());
        encoder.read_to_end(&mut compressed).expect("reading from memory doesn't fail");
        Self { compressed: PICTURES.intern(compressed), size: pixels.len() }
    }

    pub fn pixels(&self) -> Vec<u8> {
        let mut pixels = Vec::with_capacity(self.size);
        DeflateDecoder::new(&*self.compressed).read_to_end(&mut pixels).expect("it was compressed here");
        pixels
    }

    /// How many bytes the pixels have
    pub fn size(&self) -> usize {
        self.size
    }

    /// Width and height, or `None` if Bedrock has no use for that size
    pub fn dimensions(&self) -> Option<(u32, u32)> {
        image_size(self.size)
    }

    /// How many bytes it needs now
    pub fn compressed_size(&self) -> usize {
        self.compressed.len()
    }
}

impl fmt::Debug for Picture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Picture({} bytes)", self.size)
    }
}

impl From<&[u8]> for Picture {
    fn from(pixels: &[u8]) -> Self {
        Self::new(pixels)
    }
}

impl From<Vec<u8>> for Picture {
    fn from(pixels: Vec<u8>) -> Self {
        Self::new(&pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_stay_the_same_and_equal_ones_are_shared() {
        let noise: Vec<u8> = (0..16384u32).map(|index| (index.wrapping_mul(0x9E37_79B9) >> 24) as u8).collect();
        for pixels in [Vec::new(), vec![7; 16384], noise] {
            let picture = Picture::new(&pixels);
            assert_eq!((picture.size(), picture.pixels()), (pixels.len(), pixels.clone()));
            assert!(Arc::ptr_eq(&picture.compressed, &Picture::new(&pixels).compressed));
        }
        assert!(Picture::new(&[7; 16384]).compressed_size() < 100);
        assert_ne!(Picture::new(&[7; 16384]), Picture::new(&[8; 16384]));
    }
}
