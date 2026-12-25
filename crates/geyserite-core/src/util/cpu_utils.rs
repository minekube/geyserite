//! CPU utility functions
//!
//! Ported from: org/geysermc/geyser/util/CpuUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/CpuUtils.java
//!
//! Utilities for detecting CPU information.

#[cfg(any(target_os = "windows", target_os = "macos"))]
use std::process::Command;

/// Try to get the processor name
pub fn try_get_processor_name() -> String {
    #[cfg(target_os = "linux")]
    {
        get_linux_processor_name().unwrap_or_else(|e| e.to_string())
    }

    #[cfg(target_os = "windows")]
    {
        get_windows_processor_name().unwrap_or_else(|e| e.to_string())
    }

    #[cfg(target_os = "macos")]
    {
        get_macos_processor_name().unwrap_or_else(|e| e.to_string())
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        "unknown".to_string()
    }
}

/// Get Linux processor name from /proc/cpuinfo
#[cfg(target_os = "linux")]
fn get_linux_processor_name() -> Result<String, Box<dyn std::error::Error>> {
    let contents = std::fs::read_to_string("/proc/cpuinfo")?;

    for line in contents.lines() {
        // Split on whitespace : whitespace pattern
        if let Some((key, value)) = line.split_once(':') {
            let key = key.trim();
            let value = value.trim();
            if key == "model name" || key == "Processor" {
                return Ok(value.to_string());
            }
        }
    }

    Ok("unknown".to_string())
}

/// Get Windows processor name from registry
#[cfg(target_os = "windows")]
fn get_windows_processor_name() -> Result<String, Box<dyn std::error::Error>> {
    let output = Command::new("reg")
        .args([
            "query",
            r#"HKLM\HARDWARE\DESCRIPTION\System\CentralProcessor\0"#,
            "/v",
            "ProcessorNameString",
        ])
        .output()?;

    let result = String::from_utf8_lossy(&output.stdout);
    
    // Find REG_SZ token and extract value after it
    if let Some(pos) = result.find("REG_SZ") {
        let value = result[pos + 6..].trim();
        if !value.is_empty() {
            return Ok(value.to_string());
        }
    }

    Ok("unknown".to_string())
}

/// Get macOS processor name
#[cfg(target_os = "macos")]
fn get_macos_processor_name() -> Result<String, Box<dyn std::error::Error>> {
    let output = Command::new("sysctl")
        .args(["-n", "machdep.cpu.brand_string"])
        .output()?;

    let result = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if result.is_empty() {
        Ok("unknown".to_string())
    } else {
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_processor_name() {
        let name = try_get_processor_name();
        // Should return something, not panic
        assert!(!name.is_empty());
    }
}
