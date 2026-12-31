//! Puts what is read from `resources/` into the binary, so that it runs without the source tree.
//! What gets smaller by it is compressed. `src/resources.rs` reads the table this writes.

#![expect(clippy::unwrap_used, reason = "the build shall stop")]

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

use flate2::write::GzEncoder;
use flate2::Compression;

/// What starts like this is only read by the tests that make the files in `tables/`
const IN_TABLES: &[&str] = &[
    "bedrock/block_palette.",
    "bedrock/creative_items.",
    "bedrock/data_driven_blocks.",
    "bedrock/item_components.",
    "bedrock/item_tags.",
    "bedrock/runtime_item_states.",
    "mappings/block_hardness.json",
    "mappings/block_shapes.nbt",
    "mappings/block_states.json",
    "mappings/blocks.nbt",
    "mappings/collisions.nbt",
    "mappings/item_data_components.json",
    "mappings/items.json",
    "mappings/particle_dust_colors.json",
    "mappings/sounds.json",
];

fn main() -> io::Result<()> {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../resources");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", root.display());

    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let packed = out.join("resources");
    if packed.exists() {
        fs::remove_dir_all(&packed)?;
    }
    fs::create_dir_all(&packed)?;

    let mut names = Vec::new();
    list(&root, "", &mut names)?;
    names.retain(|name| !IN_TABLES.iter().any(|start| name.starts_with(start)));
    names.sort();

    // Sorted by name, for a binary search
    let mut table = String::from("&[\n");
    for (index, name) in names.iter().enumerate() {
        let content = fs::read(root.join(name))?;
        let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
        encoder.write_all(&content)?;
        let smaller = encoder.finish()?;
        let compressed = smaller.len() < content.len() / 10 * 9;

        let file = packed.join(index.to_string());
        fs::write(&file, if compressed { smaller } else { content })?;
        writeln!(table, "({name:?}, {compressed}, include_bytes!({file:?})),").unwrap();
    }
    table.push(']');
    fs::write(out.join("resources.rs"), table)
}

/// The files below `folder`, named relative to `resources/` with `/` between the parts.
fn list(folder: &Path, prefix: &str, names: &mut Vec<String>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let file_name = entry.file_name().into_string().expect("resource names are UTF-8");
        if file_name.starts_with('.') {
            continue;
        }
        let name = format!("{prefix}{file_name}");
        if entry.file_type()?.is_dir() {
            list(&entry.path(), &format!("{name}/"), names)?;
        } else {
            names.push(name);
        }
    }
    Ok(())
}
