//! Lets the kernel end this process before others if the memory of the machine or container runs out
//!
//! That is for a parent process that runs Geyserite as its child and wants to stay itself. It is off unless
//! `GEYSER_OOM_SCORE_ADJ` is set, as the kernel would end others first otherwise that need more.
//!
//! No Java counterpart: Java Geyser leaves this to whoever starts it.

use std::path::Path;

const VARIABLE: &str = "GEYSER_OOM_SCORE_ADJ";
const FILE: &str = "/proc/self/oom_score_adj";

/// Applies the variable. Nothing that goes wrong here is worth not to start.
pub fn apply() {
    let Ok(value) = std::env::var(VARIABLE) else { return };
    match write(&value, Path::new(FILE)) {
        Ok(value) => tracing::info!("The score of this process is adjusted by {value} for when the memory runs out"),
        Err(error) => tracing::warn!("{VARIABLE} is ignored: {error}"),
    }
}

fn write(value: &str, file: &Path) -> anyhow::Result<i32> {
    let value: i32 = value.trim().parse()?;
    // What Linux knows, from never to always first
    anyhow::ensure!((-1000..=1000).contains(&value), "{value} is not between -1000 and 1000");
    // Never created: other systems have no such file
    let mut file = std::fs::OpenOptions::new().write(true).open(file)?;
    std::io::Write::write_all(&mut file, value.to_string().as_bytes())?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_the_kernel_knows_is_written() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("oom_score_adj");
        assert!(write("500", &file).is_err());
        assert!(!file.exists());
        std::fs::write(&file, "").unwrap();
        for wrong in ["", "much", "1001", "-1001", "1.5"] {
            assert!(write(wrong, &file).is_err(), "{wrong}");
        }
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "");
        assert_eq!(write(" 500 ", &file).unwrap(), 500);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "500");
    }

    /// In a process of its own, as this can't be taken back without permission
    #[test]
    #[cfg(target_os = "linux")]
    fn the_kernel_takes_it() {
        const CHILD: &str = "GEYSERITE_TEST_OOM_SCORE";
        if std::env::var_os(CHILD).is_some() {
            apply();
            assert_eq!(std::fs::read_to_string(FILE).unwrap().trim(), "1000");
            return;
        }
        let name = std::thread::current().name().unwrap().to_owned();
        let mut child = std::process::Command::new(std::env::current_exe().unwrap());
        // Nobody needs permission for more, and a container can have almost that much already
        let output = child.args([&name, "--exact"]).env(CHILD, "1").env(VARIABLE, "1000").output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
        assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
    }
}
