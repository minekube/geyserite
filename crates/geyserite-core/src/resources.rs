//! The files of `resources/`, which `build.rs` puts into the binary.
//!
//! Named as in Java, where they are looked up in the jar: `mappings/blocks.nbt`. Nothing is kept
//! after reading, so a caller that parses a file once doesn't hold on to its text.
//!
//! Ported from: org/geysermc/geyser/GeyserResources.java

use std::borrow::Cow;
use std::io::Read;

use flate2::read::GzDecoder;

/// Name, whether it is compressed, and content, sorted by name.
static RESOURCES: &[(&str, bool, &[u8])] = include!(concat!(env!("OUT_DIR"), "/resources.rs"));

/// The content of a file, or `None` if there is no such file.
pub fn read(name: &str) -> Option<Cow<'static, [u8]>> {
    let Ok(index) = RESOURCES.binary_search_by_key(&name, |(name, ..)| name) else { return read_source(name) };
    let (_, compressed, content) = RESOURCES[index];
    if !compressed {
        return Some(Cow::Borrowed(content));
    }
    let mut decompressed = Vec::new();
    GzDecoder::new(content)
        .read_to_end(&mut decompressed)
        .expect("resources are compressed by the build");
    Some(Cow::Owned(decompressed))
}

/// The files that `build.rs` leaves out are only for the tests, which make the files in `tables/`.
fn read_source(name: &str) -> Option<Cow<'static, [u8]>> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources");
    cfg!(test).then(|| std::fs::read(std::path::Path::new(root).join(name)).ok().map(Cow::Owned))?
}

/// The text of a file that has to be there.
pub fn text(name: &str) -> String {
    let content = read(name).unwrap_or_else(|| panic!("there is no resource {name}"));
    String::from_utf8(content.into_owned()).unwrap_or_else(|_| panic!("resource {name} is not text"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table has every file, and reading one gives what is on disk.
    #[test]
    fn has_what_is_in_the_folder() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources");
        let names = [
            "GeyserIntegratedPack.mcpack",
            "bedrock/skin/geometry.humanoid.customskull.json",
            "languages/texts/en_US.properties",
            "mappings/biomes.json",
        ];
        let is_compressed = |name| {
            let (_, is_compressed, _) = RESOURCES.iter().find(|(it, ..)| *it == name).expect("it is in the binary");
            *is_compressed
        };
        assert!(!is_compressed(names[0]) && names[1..].iter().all(|name| is_compressed(name)));
        for name in names {
            let on_disk = std::fs::read(root.join(name)).unwrap();
            assert!(read(name).unwrap() == on_disk, "{name} differs");
        }
        assert!(read("mappings/no_such_file.json").is_none());
        assert!(RESOURCES.windows(2).all(|pair| pair[0].0 < pair[1].0));
    }
}
