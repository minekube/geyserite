//! Secrets in the config, given as such or as the file that holds them.
//!
//! Ported from: org/cloudburstmc/netty/util/nethernet/SecretValue.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/util/nethernet/SecretValue.java

use std::path::Path;

use anyhow::{bail, Context};

/// A file above this is something other than a secret.
const MAX_BYTES: u64 = 16384;

/// The secret itself. Reads it from a file if `value` starts with `file:` or looks like a path, where a
/// relative one starts at `folder`.
pub(super) fn resolve(value: &str, folder: &Path) -> anyhow::Result<String> {
    let trimmed = value.trim();
    let path = match trimmed.strip_prefix("file:") {
        Some(path) => Path::new(path),
        None if ["./", "../"].iter().any(|start| trimmed.starts_with(start)) || Path::new(trimmed).is_absolute() => {
            Path::new(trimmed)
        }
        None => return Ok(value.to_owned()),
    };
    let file = folder.join(path);
    read(&file).with_context(|| format!("Could not read the secret at {}", file.display()))
}

fn read(file: &Path) -> anyhow::Result<String> {
    let metadata = std::fs::metadata(file)?;
    if !metadata.is_file() {
        bail!("not a readable file");
    }
    if metadata.len() > MAX_BYTES {
        bail!("larger than {MAX_BYTES} bytes");
    }
    let secret = std::fs::read_to_string(file)?;
    // Editors and echo end a file with one, and it is never part of the secret
    let without = ["\r\n", "\n", "\r"].iter().find_map(|end| secret.strip_suffix(end));
    Ok(without.unwrap_or(&secret).to_owned())
}

/// Ported from: org/cloudburstmc/netty/util/nethernet/SecretValueTest.java
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_what_names_no_file_as_itself() {
        for value in ["hunter2", "", "   ", "p@ss:word", "not/a/reference", "a\0b"] {
            assert_eq!(resolve(value, Path::new("")).unwrap(), value);
        }
    }

    #[test]
    fn reads_each_way_of_naming_a_file() {
        let folder = tempfile::tempdir().unwrap();
        let secret = folder.path().join("key.txt");
        std::fs::write(&secret, "opensesame").unwrap();
        let absolute = secret.display();
        let climbing = format!("../{}/key.txt", folder.path().file_name().unwrap().to_str().unwrap());
        for value in ["file:key.txt", "./key.txt", &climbing, &absolute.to_string(), &format!("  file:{absolute}  ")] {
            assert_eq!(resolve(value, folder.path()).unwrap(), "opensesame", "{value}");
        }
    }

    #[test]
    fn drops_only_the_line_end_of_a_file() {
        let folder = tempfile::tempdir().unwrap();
        for (contents, secret) in [
            ("hunter2\n", "hunter2"),
            ("two words\r\n", "two words"),
            ("opensesame\r", "opensesame"),
            (" padded ", " padded "),
        ] {
            std::fs::write(folder.path().join("secret"), contents).unwrap();
            assert_eq!(resolve("file:secret", folder.path()).unwrap(), secret);
        }
    }

    #[test]
    fn names_the_file_it_cannot_use() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("huge"), "x".repeat(16385)).unwrap();
        std::fs::create_dir(folder.path().join("folder")).unwrap();
        for name in ["absent", "huge", "folder"] {
            let refused = resolve(&format!("file:{name}"), folder.path()).unwrap_err().to_string();
            assert!(refused.contains(folder.path().join(name).to_str().unwrap()), "{refused}");
        }
    }
}
