//! Ends what is nested too deeply before the stack does
//!
//! No Java counterpart: Java has no limit, so it still reads a bundle that is nested 1500 levels deep.
//! Even deeper it throws a `StackOverflowError` and only loses the packet. Here that would end the
//! process, with everybody who plays.

use std::cell::Cell;

/// How deep items, effects and slot displays can be nested in each other, all of them together.
///
/// This limit is ours, packets that go deeper are lost. In vanilla a bundle has room for 16 of them
/// in each other, and nothing else gets that deep. With 64 more than half of the stack is left for
/// the code that handles the packet. NBT has its own limit, because the deepest item can have some.
pub const MAX_NESTING: usize = 64;

thread_local! {
    static DEPTH: Cell<usize> = const { Cell::new(0) };
}

/// Something is nested deeper than [`MAX_NESTING`]
#[derive(Debug)]
pub struct TooDeep;

impl std::fmt::Display for TooDeep {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Nested too deeply")
    }
}

/// One level of the nesting, until it is dropped
#[must_use]
pub struct Level(());

impl Drop for Level {
    fn drop(&mut self) {
        DEPTH.set(DEPTH.get() - 1);
    }
}

/// Goes one level deeper. Whatever reads something that can contain itself has to do that first.
pub fn enter() -> Result<Level, TooDeep> {
    if DEPTH.get() == MAX_NESTING {
        return Err(TooDeep);
    }
    DEPTH.set(DEPTH.get() + 1);
    Ok(Level(()))
}

#[cfg(test)]
mod tests {
    use bytes::{Bytes, BytesMut};

    use super::*;
    use crate::data::recipe::SlotDisplayData;
    use crate::data::{read_data_component_patch, write_data_component_patch, DataComponentType};

    /// What the threads that handle packets have
    const STACK: usize = 2 * 1024 * 1024;

    /// NBT as deep as it may be
    fn deepest_nbt() -> Vec<u8> {
        let mut nbt = vec![10];
        nbt.extend([10, 0, 1, b'a'].repeat(255));
        nbt.extend([9, 0, 1, b'a']);
        nbt.extend([9, 0, 0, 0, 1].repeat(255));
        nbt.extend([0; 5]);
        nbt.extend([0; 256]);
        nbt
    }

    /// A component with an item, or a predicate for one, that has the other component
    fn around(kind: DataComponentType, component: &[u8]) -> Vec<u8> {
        use DataComponentType::*;
        let item = [&[1, 1, 1, 0], component].concat();
        let value = match kind {
            BundleContents | ChargedProjectiles => [&[1][..], &item].concat(),
            Container => [&[1, 1][..], &item].concat(),
            UseRemainder | SulfurCubeContent => item,
            PotDecorations => [&[1][..], &item, &[0; 3]].concat(),
            CanBreak | CanPlaceOn => [&[1, 0, 0, 0, 1], component, &[0]].concat(),
            other => panic!("{other:?} has no items"),
        };
        [&[kind as u8][..], &value].concat()
    }

    const KINDS: [DataComponentType; 8] = [
        DataComponentType::BundleContents,
        DataComponentType::ChargedProjectiles,
        DataComponentType::Container,
        DataComponentType::UseRemainder,
        DataComponentType::SulfurCubeContent,
        DataComponentType::CanBreak,
        DataComponentType::CanPlaceOn,
        DataComponentType::PotDecorations,
    ];

    /// The components of an item with others in it. The deepest one has the deepest NBT.
    fn items(kinds: &[DataComponentType], depth: usize) -> Bytes {
        let custom_data = [&[DataComponentType::CustomData as u8][..], &deepest_nbt()].concat();
        let component = (1..depth).fold(custom_data, |inner, level| around(kinds[level % kinds.len()], &inner));
        [&[1, 0], &component[..]].concat().into()
    }

    /// Does everything with what was read that goes through all of it
    fn use_patch(bytes: Bytes) -> bool {
        let Ok(patch) = read_data_component_patch(&mut bytes.clone()) else { return false };
        for untrusted in [false, true] {
            write_data_component_patch(&mut BytesMut::new(), &patch, untrusted);
        }
        let mut written = BytesMut::new();
        write_data_component_patch(&mut written, &patch, false);
        assert_eq!(written, bytes);
        patch.content_hash();
        assert!(patch == patch.clone());
        assert!(!format!("{patch:?}").is_empty());
        true
    }

    fn on_a_small_stack(run: impl FnOnce() + Send + 'static) {
        std::thread::Builder::new().stack_size(STACK).spawn(run).unwrap().join().unwrap();
    }

    #[test]
    fn items_end_before_the_stack_does() {
        for kinds in KINDS.map(|kind| vec![kind]).into_iter().chain([KINDS.to_vec()]) {
            on_a_small_stack(move || {
                assert!(use_patch(items(&kinds, MAX_NESTING)), "{kinds:?}");
                assert!(!use_patch(items(&kinds, MAX_NESTING + 1)), "{kinds:?}");
                assert!(!use_patch(items(&kinds, 2000)), "{kinds:?}");
                // What failed doesn't count for the next packet
                assert!(use_patch(items(&kinds, MAX_NESTING)), "{kinds:?}");
            });
        }
    }

    #[test]
    fn effects_end_before_the_stack_does() {
        let potion = |depth: usize| {
            let mut bytes = vec![1, 0, DataComponentType::PotionContents as u8, 0, 0, 1, 0];
            bytes.extend([0, 0, 0, 0, 0, 1].repeat(depth - 1));
            bytes.extend([0, 0, 0, 0, 0, 0, 0]);
            Bytes::from(bytes)
        };
        on_a_small_stack(move || {
            // The potion is a level, too
            assert!(use_patch(potion(MAX_NESTING - 1)));
            assert!(!use_patch(potion(MAX_NESTING)));
            assert!(!use_patch(potion(100_000)));
        });
    }

    #[test]
    fn slot_displays_end_before_the_stack_does() {
        // Composites with an item that has others in it
        let display = |depth: usize, items_in_it: usize| {
            let mut bytes = [10, 1].repeat(depth - 1);
            bytes.extend([5, 1, 1]);
            bytes.extend(items(&KINDS, items_in_it));
            Bytes::from(bytes)
        };
        let works = |bytes: Bytes| {
            let Ok(display) = SlotDisplayData::read(&mut bytes.clone()) else { return false };
            let mut written = BytesMut::new();
            display.write(&mut written);
            assert!(written == bytes && display == display.clone() && !format!("{display:?}").is_empty());
            true
        };
        on_a_small_stack(move || {
            let half = MAX_NESTING / 2;
            assert!(works(display(half, MAX_NESTING - half)));
            assert!(!works(display(half, MAX_NESTING - half + 1)));
            assert!(works(display(MAX_NESTING - 1, 1)));
            assert!(!works(display(100_000, 1)));
        });
    }
}
