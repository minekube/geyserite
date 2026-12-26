//! Tables that are read where they are in the binary. Nothing is parsed at the start, and the system
//! only loads the pages that somebody looks at.
//!
//! The files in `tables/` are made from the mappings in `resources/`. For each of them a test called
//! `..._table_fits` reads the mappings, and compares the result with the file. After a change of the
//! mappings this writes them: `GEYSERITE_WRITE_TABLES=1 cargo test -p geyserite-core --lib table_fits`.
//! Some are made from others, as they are in the binary, so run it again until it passes.
//! For a new table, create an empty file first, as the program doesn't compile without it.
//!
//! The right bytes can still be read in a wrong way, for example with another size of the numbers. So
//! every table needs a second test: it calls what the program uses, for every entry of every version,
//! and compares that with the mappings.
//!
//! No Java counterpart: Java reads the mappings when it starts.

/// A list of parts that can differ in length. A whole file is one, and a part can be one as well.
///
/// It starts with the number of parts and where each of them ends, as little endian `u32`.
#[derive(Debug, Clone, Copy)]
pub struct Parts(&'static [u8]);

impl Parts {
    pub const fn new(bytes: &'static [u8]) -> Self {
        Self(bytes)
    }

    /// The number of parts, and then where they end
    fn header(self) -> Numbers<4> {
        Numbers(self.0)
    }

    pub fn len(self) -> usize {
        self.header().at(0)
    }

    pub fn is_empty(self) -> bool {
        self.len() == 0
    }

    pub fn get(self, index: usize) -> Option<&'static [u8]> {
        (index < self.len()).then(|| self.at(index))
    }

    /// Panics if there is no such part, as for a slice. For what the table itself refers to.
    pub fn at(self, index: usize) -> &'static [u8] {
        let (count, header) = (self.len(), self.header());
        assert!(index < count, "there is no part {index}, only {count}");
        let start = if index == 0 { 0 } else { header.at(index) };
        let content = &self.0[4 * (count + 1)..];
        &content[start..header.at(index + 1)]
    }

    /// Like [`Self::at`], for a part that is a list itself
    pub fn parts(self, index: usize) -> Parts {
        Parts(self.at(index))
    }

    /// Like [`Self::at`], for a part that consists of numbers
    pub fn numbers<const SIZE: usize>(self, index: usize) -> Numbers<SIZE> {
        Numbers(self.at(index))
    }

    /// Like [`Self::at`], for a part that is text
    pub fn text(self, index: usize) -> &'static str {
        std::str::from_utf8(self.at(index)).expect("the part is text")
    }

    pub fn iter(self) -> impl ExactSizeIterator<Item = &'static [u8]> {
        (0..self.len()).map(move |index| self.at(index))
    }

    /// Where a part is in a list that was made with `making::sorted_parts`
    pub fn find(self, part: impl AsRef<[u8]>) -> Option<usize> {
        let (mut low, mut high) = (0, self.len());
        while low < high {
            let middle = (low + high) / 2;
            match self.at(middle).cmp(part.as_ref()) {
                std::cmp::Ordering::Less => low = middle + 1,
                std::cmp::Ordering::Equal => return Some(middle),
                std::cmp::Ordering::Greater => high = middle,
            }
        }
        None
    }
}

/// Little endian numbers, each with a size of 1 to 4 bytes. They have no sign, so what can be negative is
/// put in as `number as u16`, and has to be turned back.
#[derive(Debug, Clone, Copy, Default)]
pub struct Numbers<const SIZE: usize>(&'static [u8]);

impl<const SIZE: usize> Numbers<SIZE> {
    pub fn len(self) -> usize {
        self.0.len() / SIZE
    }

    pub fn is_empty(self) -> bool {
        self.0.is_empty()
    }

    pub fn get(self, index: usize) -> Option<usize> {
        (index < self.len()).then(|| self.at(index))
    }

    /// Panics if there is no such number, as for a slice. For what the table itself refers to.
    pub fn at(self, index: usize) -> usize {
        // Read byte by byte, as it can be at any place in the memory
        let mut bytes = [0; 4];
        bytes[..SIZE].copy_from_slice(&self.0[SIZE * index..][..SIZE]);
        u32::from_le_bytes(bytes) as usize
    }

    /// Like the method of slices: how many numbers are in front of the first that is not `before`
    pub fn partition_point(self, before: impl Fn(usize) -> bool) -> usize {
        let (mut low, mut high) = (0, self.len());
        while low < high {
            let middle = (low + high) / 2;
            if before(self.at(middle)) {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        low
    }

    pub fn iter(self) -> impl ExactSizeIterator<Item = usize> {
        (0..self.len()).map(move |index| self.at(index))
    }
}

/// What the tests need to make the files
#[cfg(test)]
pub(crate) mod making {
    use std::collections::HashMap;

    pub fn parts<P: AsRef<[u8]>>(parts: impl IntoIterator<Item = P>) -> Vec<u8> {
        let (mut ends, mut content) = (Vec::new(), Vec::new());
        for part in parts {
            content.extend_from_slice(part.as_ref());
            ends.push(content.len());
        }
        let count = ends.len();
        [numbers::<4>([count]), numbers::<4>(ends), content].concat()
    }

    /// For lists in which `Parts::find` looks for something
    pub fn sorted_parts<P: AsRef<[u8]>>(sorted: impl IntoIterator<Item = P>) -> Vec<u8> {
        let sorted: Vec<_> = sorted.into_iter().collect();
        let in_order = sorted.windows(2).all(|pair| pair[0].as_ref() < pair[1].as_ref());
        assert!(in_order, "the parts are not sorted, or some are equal");
        parts(sorted)
    }

    pub fn numbers<const SIZE: usize>(numbers: impl IntoIterator<Item = usize>) -> Vec<u8> {
        let mut bytes = Vec::new();
        for number in numbers {
            let all = number.to_le_bytes();
            let (number, rest) = all.split_at(SIZE);
            assert!(rest.iter().all(|byte| *byte == 0), "a number needs more than {SIZE} bytes");
            bytes.extend(number);
        }
        bytes
    }

    /// Gives the same number to parts that are equal
    #[derive(Default)]
    pub struct Distinct {
        pub parts: Vec<Vec<u8>>,
        numbers: HashMap<Vec<u8>, usize>,
    }

    impl Distinct {
        pub fn number_of(&mut self, part: impl AsRef<[u8]>) -> usize {
            if let Some(number) = self.numbers.get(part.as_ref()) {
                return *number;
            }
            let (number, part) = (self.parts.len(), part.as_ref().to_vec());
            self.numbers.insert(part.clone(), number);
            self.parts.push(part);
            number
        }
    }

    /// Compares a file in `tables/` with what the mappings give, and writes it if that was asked for. That
    /// fails as well, because the binary still has the old one.
    pub fn check(name: &str, file: &[u8], made: &[u8]) {
        if file == made {
            return;
        }
        if std::env::var_os("GEYSERITE_WRITE_TABLES").is_none_or(|value| value != "1") {
            panic!("tables/{name} doesn't fit the mappings, see `tables.rs`");
        }
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tables");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(name), made).unwrap();
        panic!("tables/{name} is new now, and others can be made from it: run the same again until it passes");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leak(bytes: Vec<u8>) -> Parts {
        Parts::new(bytes.leak())
    }

    #[test]
    fn parts_and_numbers_are_read_as_they_were_written() {
        let texts = making::sorted_parts(["", "apple", "pear"]);
        let sizes = making::numbers::<3>([0, 1, 0xab_cd_ef]);
        // One byte in front, so nothing in it is aligned
        let table = leak(making::parts([vec![7], texts, sizes, making::parts::<&str>([])]));
        assert_eq!((table.len(), table.at(0)), (4, &[7][..]));
        assert_eq!((table.get(4), table.get(3).map(<[u8]>::len)), (None, Some(4)));

        let texts = table.parts(1);
        assert_eq!((0..3).map(|index| texts.text(index)).collect::<Vec<_>>(), ["", "apple", "pear"]);
        assert_eq!(["", "apple", "pear"].map(|text| texts.find(text)), [Some(0), Some(1), Some(2)]);
        assert_eq!(["a", "banana", "zebra"].map(|text| texts.find(text)), [None; 3]);
        assert!(table.parts(3).is_empty() && table.parts(3).find("").is_none());

        let sizes = table.numbers::<3>(2);
        assert_eq!(sizes.iter().collect::<Vec<_>>(), [0, 1, 0xab_cd_ef]);
        assert_eq!((sizes.get(2), sizes.get(3)), (Some(0xab_cd_ef), None));
        assert_eq!([0, 1, 2, usize::MAX].map(|limit| sizes.partition_point(|size| size < limit)), [0, 1, 2, 3]);
    }

    #[test]
    fn the_format_is_the_same_on_every_machine() {
        assert_eq!(making::parts(["a", "bcd"]), b"\x02\0\0\0\x01\0\0\0\x04\0\0\0abcd");
        assert_eq!(making::numbers::<2>([1, 0x1234]), b"\x01\0\x34\x12");
    }

    #[test]
    fn equal_parts_get_the_same_number() {
        let mut distinct = making::Distinct::default();
        assert_eq!(["a", "b", "a"].map(|part| distinct.number_of(part)), [0, 1, 0]);
        assert_eq!(distinct.parts, [b"a", b"b"]);
    }

    #[test]
    #[should_panic(expected = "the parts are not sorted")]
    fn a_list_to_search_in_has_to_be_sorted() {
        making::sorted_parts(["b", "a"]);
    }

    #[test]
    #[should_panic(expected = "a number needs more than 1 bytes")]
    fn numbers_that_are_too_large_are_noticed() {
        making::numbers::<1>([256]);
    }
}
