//! Puts everything in `resources/` into the binary, so that it runs without the source tree.
//! What gets smaller by it is compressed. `src/resources.rs` reads the table this writes.
//! Also tells `src/util/build_data.rs` what the build is made from.

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs, io};

use flate2::write::GzEncoder;
use flate2::Compression;

fn main() -> io::Result<()> {
    describe_build();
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

/// The branch, the commit, and the number the build server gives the build.
fn describe_build() {
    for variable in ["GEYSERITE_BRANCH", "GEYSERITE_COMMIT", "GEYSERITE_BUILD_NUMBER"] {
        println!("cargo:rerun-if-env-changed={variable}");
    }
    for file in ["HEAD", "logs/HEAD"] {
        if let Some(path) = git(&["rev-parse", "--path-format=absolute", "--git-path", file]) {
            println!("cargo:rerun-if-changed={path}");
        }
    }
    // A container is built without the repository, so the environment can tell instead
    let given = |variable| env::var(variable).ok().filter(|value| !value.is_empty());
    let known = |variable, arguments: &[&str]| {
        given(variable).or_else(|| git(arguments)).unwrap_or_else(|| "unknown".to_owned())
    };
    let number = given("GEYSERITE_BUILD_NUMBER").unwrap_or_else(|| "0".to_owned());
    println!("cargo:rustc-env=GEYSERITE_BRANCH={}", known("GEYSERITE_BRANCH", &["rev-parse", "--abbrev-ref", "HEAD"]));
    println!("cargo:rustc-env=GEYSERITE_COMMIT={}", known("GEYSERITE_COMMIT", &["rev-parse", "HEAD"]));
    println!("cargo:rustc-env=GEYSERITE_BUILD_NUMBER={number}");
}

/// What git prints, or nothing if the source does not come with a repository.
fn git(arguments: &[&str]) -> Option<String> {
    let output = Command::new("git").args(arguments).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?.trim().to_owned();
    (output.status.success() && !text.is_empty()).then_some(text)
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
