//! Bootstrap dump information
//!
//! Ported from: org/geysermc/geyser/dump/BootstrapDumpInfo.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/dump/BootstrapDumpInfo.java
//!
//! Contains information about the Geyser bootstrap for debug dumps.

use crate::util::platform_type::PlatformType;

/// Bootstrap dump information
///
/// Contains platform and plugin information for debug dumps.
#[derive(Debug, Clone)]
pub struct BootstrapDumpInfo {
    /// Platform type
    pub platform: PlatformType,
    /// List of plugins
    pub plugins: Vec<PluginInfo>,
    /// Listener information
    pub listeners: Vec<ListenerInfo>,
}

impl BootstrapDumpInfo {
    /// Create new bootstrap dump info
    pub fn new(platform: PlatformType) -> Self {
        Self {
            platform,
            plugins: Vec::new(),
            listeners: Vec::new(),
        }
    }

    /// Add a plugin
    pub fn add_plugin(&mut self, plugin: PluginInfo) {
        self.plugins.push(plugin);
    }

    /// Add a listener
    pub fn add_listener(&mut self, listener: ListenerInfo) {
        self.listeners.push(listener);
    }
}

impl Default for BootstrapDumpInfo {
    fn default() -> Self {
        Self::new(PlatformType::standalone())
    }
}

/// Plugin information for dumps
#[derive(Debug, Clone)]
pub struct PluginInfo {
    /// Whether the plugin is enabled
    pub enabled: bool,
    /// Plugin name
    pub name: String,
    /// Plugin version
    pub version: String,
    /// Main class
    pub main: String,
    /// Plugin authors
    pub authors: Vec<String>,
}

impl PluginInfo {
    /// Create new plugin info
    pub fn new(
        name: impl Into<String>,
        version: impl Into<String>,
        enabled: bool,
    ) -> Self {
        Self {
            enabled,
            name: name.into(),
            version: version.into(),
            main: String::new(),
            authors: Vec::new(),
        }
    }

    /// Set main class
    pub fn with_main(mut self, main: impl Into<String>) -> Self {
        self.main = main.into();
        self
    }

    /// Add authors
    pub fn with_authors(mut self, authors: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.authors = authors.into_iter().map(|a| a.into()).collect();
        self
    }
}

/// Listener information for dumps
///
/// Note: IP addresses should be censored using AsteriskSerializer
#[derive(Debug, Clone)]
pub struct ListenerInfo {
    /// IP address (may be censored)
    pub ip: String,
    /// Port number
    pub port: u16,
}

impl ListenerInfo {
    /// Create new listener info
    pub fn new(ip: impl Into<String>, port: u16) -> Self {
        Self {
            ip: ip.into(),
            port,
        }
    }

    /// Create with censored IP
    pub fn censored(port: u16) -> Self {
        Self {
            ip: "***".to_string(),
            port,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bootstrap_dump() {
        let mut dump = BootstrapDumpInfo::new(PlatformType::standalone());
        dump.add_plugin(PluginInfo::new("TestPlugin", "1.0.0", true));
        dump.add_listener(ListenerInfo::new("0.0.0.0", 19132));
        
        assert_eq!(dump.plugins.len(), 1);
        assert_eq!(dump.listeners.len(), 1);
    }

    #[test]
    fn test_plugin_info() {
        let plugin = PluginInfo::new("MyPlugin", "2.0.0", true)
            .with_main("com.example.Main")
            .with_authors(["Author1", "Author2"]);
        
        assert_eq!(plugin.name, "MyPlugin");
        assert_eq!(plugin.authors.len(), 2);
    }

    #[test]
    fn test_listener_censored() {
        let listener = ListenerInfo::censored(19132);
        assert_eq!(listener.ip, "***");
        assert_eq!(listener.port, 19132);
    }
}
