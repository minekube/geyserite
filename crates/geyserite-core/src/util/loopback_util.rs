//! Windows loopback exemption utilities for Minecraft UWP
//!
//! Ported from: org/geysermc/geyser/util/LoopbackUtil.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/LoopbackUtil.java

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const CHECK_EXEMPTION: &str = "CheckNetIsolation LoopbackExempt -s";
const LOOPBACK_COMMAND: &str = "CheckNetIsolation LoopbackExempt -a -n=Microsoft.MinecraftUWP_8wekyb3d8bbwe";
/// This string needs to be checked in the event Minecraft is not installed - no Minecraft string will be present in the checkExemption command.
const MINECRAFT_APPLICATION: &str = "S-1-15-2-1958404141-86561845-1752920682-3514627264-368642714-62675701-733520436";

/// Check if loopback exemption is needed for Minecraft UWP on Windows
///
/// # Returns
/// `true` if loopback is not addressed properly, `false` otherwise
pub fn needs_loopback() -> bool {
    // Check if we're on Windows 10 or 11
    if let Ok(os) = env::var("OS") {
        if !os.eq_ignore_ascii_case("Windows_NT") {
            return false;
        }
    } else {
        return false;
    }

    // Run the check exemption command
    match Command::new("cmd")
        .args(["/c", CHECK_EXEMPTION])
        .output()
    {
        Ok(output) => {
            if let Ok(stdout) = String::from_utf8(output.stdout) {
                !stdout.contains(MINECRAFT_APPLICATION)
            } else {
                tracing::error!("Failed to parse loopback exemption check output");
                true
            }
        }
        Err(e) => {
            tracing::error!("Couldn't detect if loopback has been added on Windows: {}", e);
            true
        }
    }
}

/// Check and apply loopback exemption if needed
///
/// This will prompt the user for administrator privileges if loopback is not set up.
pub fn check_and_apply_loopback() {
    if needs_loopback() {
        // Get temp directory
        let temp_dir = env::var("TEMP")
            .or_else(|_| env::var("TMP"))
            .unwrap_or_else(|_| {
                tracing::warn!("Could not determine temp directory, using current directory");
                ".".to_string()
            });

        let bat_path = PathBuf::from(temp_dir).join("loopback_minecraft.bat");

        // Write the loopback command to a batch file
        if let Err(e) = fs::write(&bat_path, LOOPBACK_COMMAND.as_bytes()) {
            tracing::error!("Failed to write loopback batch file: {}", e);
            tracing::error!("geyser.bootstrap.loopback.failed");
            return;
        }

        // Execute the batch file with elevated privileges
        if let Err(e) = Command::new("powershell")
            .args([
                "-Command",
                &format!(
                    "Start-Process 'cmd' -ArgumentList '/c,{}' -Verb runAs",
                    bat_path.display()
                ),
            ])
            .spawn()
        {
            tracing::error!("Failed to execute loopback script: {}", e);
            tracing::error!("geyser.bootstrap.loopback.failed");
        } else {
            tracing::info!("geyser.bootstrap.loopback.added");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_os = "windows")]
    fn test_needs_loopback_check() {
        // This test just ensures the function doesn't panic
        // The actual result depends on the system state
        let _ = needs_loopback();
    }

    #[test]
    #[cfg(not(target_os = "windows"))]
    fn test_needs_loopback_non_windows() {
        // On non-Windows systems, should always return false
        assert!(!needs_loopback());
    }
}
