//! Decompresses packets without a new state for each of them
//!
//! No Java counterpart: Java has an `Inflater` for every connection, here they share a few.

use std::sync::{Mutex, PoisonError};

use flate2::{Decompress, DecompressError, FlushDecompress, Status};

/// How many states wait for the next packet. Whoever finds none makes one, so nobody waits.
const MOST_IDLE: usize = 2;

static IDLE: Mutex<Vec<Decompress>> = Mutex::new(Vec::new());

fn idle() -> std::sync::MutexGuard<'static, Vec<Decompress>> {
    IDLE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The first `size` bytes of the decompressed data, or less if there is less
pub(crate) fn inflate(data: &[u8], size: usize) -> Result<Vec<u8>, DecompressError> {
    let state = idle().pop();
    let mut state = state.unwrap_or_else(|| Decompress::new(true));
    let mut output = Vec::with_capacity(size);
    while output.len() < size {
        let (read, written) = (state.total_in(), output.len());
        // A state is lost after an error, only those that went well are used again
        let status = state.decompress_vec(&data[read as usize..], &mut output, FlushDecompress::None)?;
        let is_stuck = state.total_in() == read && output.len() == written;
        if status == Status::StreamEnd || is_stuck {
            break;
        }
    }
    // The room can be larger than what was asked for
    output.truncate(size);
    state.reset(true);
    let mut idle = idle();
    if idle.len() < MOST_IDLE {
        idle.push(state);
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use flate2::write::ZlibEncoder;
    use flate2::Compression;

    use super::*;

    fn deflated(text: &[u8]) -> Vec<u8> {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::new(6));
        encoder.write_all(text).unwrap();
        encoder.finish().unwrap()
    }

    #[test]
    fn a_used_state_reads_what_a_new_one_does() {
        let texts = [1usize, 700, 40_000, 3_000_000]
            .map(|size| (0..size).map(|at| (at * at / 7 % 251) as u8 ^ (at >> 9) as u8).collect::<Vec<_>>());
        for text in texts.iter().chain(&texts) {
            let whole = deflated(text);
            for size in [text.len(), text.len() + 1, text.len().div_ceil(2)] {
                let expected = &text[..size.min(text.len())];
                assert!(inflate(&whole, size).unwrap() == expected, "{size} of {} bytes", text.len());
            }
            // One that ends too early gives as much as a new state would, and not the rest of the one before
            // (the first half of a single byte has all of it already).
            let cut = &whole[..whole.len() / 2];
            let read = inflate(cut, text.len()).unwrap();
            assert!(
                text.starts_with(&read) && (read.len() < text.len() || text.len() == 1),
                "{} of {}",
                read.len(),
                text.len()
            );
            idle().clear();
            assert!(inflate(cut, text.len()).unwrap() == read);
        }
        assert!(idle().len() <= MOST_IDLE);
    }

    #[test]
    fn a_broken_packet_does_not_harm_the_next_one() {
        let text = [7; 5000];
        let good = deflated(&text);
        for _ in 0..3 {
            assert!(inflate(b"this is not zlib", 5000).is_err());
            assert_eq!(inflate(&good, 5000).unwrap(), text);
        }
    }
}
