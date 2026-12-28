//! What Geyser runs on, for dumps and metrics.
//!
//! Ported from: org/geysermc/geyser/dump/DumpInfo.java (`VersionInfo`)
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/dump/DumpInfo.java

use std::fs;
use std::process::Command;

/// The operating system, for Linux with the distribution.
pub fn name() -> String {
    match std::env::consts::OS {
        "linux" => ["/etc/os-release", "/usr/lib/os-release"]
            .iter()
            .filter_map(|file| fs::read_to_string(file).ok())
            .find_map(|release| distribution(&release))
            .map_or_else(|| "Linux".to_owned(), |distribution| format!("Linux ({distribution})")),
        "macos" => "Mac OS X".to_owned(),
        "windows" => "Windows".to_owned(),
        other => other.to_owned(),
    }
}

/// The version of the kernel on Linux, and of the whole system elsewhere.
pub fn version() -> String {
    let version = match std::env::consts::OS {
        "linux" => fs::read_to_string("/proc/sys/kernel/osrelease").ok(),
        "macos" => output_of("sw_vers", &["-productVersion"]),
        "windows" => output_of("cmd", &["/c", "ver"]),
        _ => None,
    };
    version.map_or_else(|| "unknown".to_owned(), |version| version.trim().to_owned())
}

/// How much memory this process holds, in bytes.
pub fn resident_memory() -> Option<u64> {
    if cfg!(target_os = "linux") {
        let status = fs::read_to_string("/proc/self/status").ok()?;
        let line = status.lines().find_map(|line| line.strip_prefix("VmRSS:"))?;
        return Some(line.split_whitespace().next()?.parse::<u64>().ok()? * 1024);
    }
    if cfg!(windows) {
        return crate::statistics::resident_bytes();
    }
    let kilobytes = output_of("ps", &["-o", "rss=", "-p", &std::process::id().to_string()])?;
    Some(kilobytes.trim().parse::<u64>().ok()? * 1024)
}

fn output_of(program: &str, arguments: &[&str]) -> Option<String> {
    let output = Command::new(program).args(arguments).output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The name and version in an os-release file.
fn distribution(release: &str) -> Option<String> {
    let value = |key: &str| {
        let line = release.lines().find_map(|line| line.trim().strip_prefix(key)?.strip_prefix('='))?.trim();
        let quoted = |quote: char| line.strip_prefix(quote)?.strip_suffix(quote);
        Some(quoted('"').or_else(|| quoted('\'')).unwrap_or(line)).filter(|value| !value.is_empty())
    };
    match (value("NAME"), value("VERSION_ID")) {
        (Some(name), Some(version)) => Some(format!("{name} {version}")),
        (Some(name), None) => Some(name.to_owned()),
        (None, _) => value("PRETTY_NAME").map(str::to_owned),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_distribution() {
        let debian = "PRETTY_NAME=\"Debian GNU/Linux 12 (bookworm)\"\nNAME=\"Debian GNU/Linux\"\nVERSION_ID=\"12\"\n";
        assert_eq!(distribution(debian).as_deref(), Some("Debian GNU/Linux 12"));
        assert_eq!(distribution("NAME='Arch Linux'\nVERSION_ID=\n").as_deref(), Some("Arch Linux"));
        assert_eq!(distribution("PRETTY_NAME=Tiny\n").as_deref(), Some("Tiny"));
        assert_eq!(distribution("nonsense"), None);
    }

    #[test]
    fn measures_itself() {
        assert!(resident_memory().unwrap() > 1024 * 1024);
        assert_ne!(version(), "unknown");
    }
}
