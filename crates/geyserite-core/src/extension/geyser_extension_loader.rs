//! Geyser extension loader
//!
//! Ported from: org/geysermc/geyser/extension/GeyserExtensionLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/extension/GeyserExtensionLoader.java

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use parking_lot::RwLock;
use regex::Regex;
use thiserror::Error;
use zip::ZipArchive;

use super::container::GeyserExtensionContainer;
use super::description::{ExtensionDescription, InvalidDescriptionError, LoadOrder};
use super::event_bus::ExtensionEventBus;
use super::logger::ExtensionLogger;
use super::traits::Extension;

/// Filter pattern for extension files (.zip archives or directories)
static EXTENSION_FILTER: std::sync::LazyLock<Regex> =
    std::sync::LazyLock::new(|| Regex::new(r"^.+\.(zip|geyserite)$").unwrap());

/// Error type for extension loading failures
#[derive(Debug, Error)]
pub enum ExtensionError {
    #[error("Invalid extension: {0}")]
    InvalidExtension(String),
    #[error("Invalid description: {0}")]
    InvalidDescription(#[from] InvalidDescriptionError),
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
    #[error("ZIP error: {0}")]
    ZipError(#[from] zip::result::ZipError),
    #[error("Missing dependency: {0}")]
    MissingDependency(String),
    #[error("Cyclical dependency between {0} and {1}")]
    CyclicalDependency(String, String),
    #[error("API version mismatch: extension requires {0}, but Geyserite provides {1}")]
    ApiVersionMismatch(String, String),
    #[error("Extension cannot use dependencies: requires API 2.9.0+, has {0}")]
    CannotUseDependencies(String),
}

/// Loads Geyser extensions from the extensions directory
///
/// Ported from: org/geysermc/geyser/extension/GeyserExtensionLoader.java
pub struct GeyserExtensionLoader {
    /// The extensions directory
    extensions_directory: PathBuf,
    /// Loaded extension containers keyed by extension ID
    extension_containers: RwLock<HashMap<String, GeyserExtensionContainer>>,
    /// Current Geyserite API version
    api_version: (u32, u32, u32),
}

impl GeyserExtensionLoader {
    /// Create a new extension loader
    pub fn new(extensions_directory: PathBuf) -> Self {
        Self {
            extensions_directory,
            extension_containers: RwLock::new(HashMap::new()),
            // Current Geyserite API version: 2.9.0
            api_version: (2, 9, 0),
        }
    }

    /// Create a new extension loader with a config folder base path
    pub fn with_config_folder(config_folder: &Path) -> Self {
        Self::new(config_folder.join("extensions"))
    }

    /// Get the extensions directory
    pub fn extensions_directory(&self) -> &PathBuf {
        &self.extensions_directory
    }

    /// Load an extension from a path
    pub fn load_extension(
        &self,
        path: &Path,
        description: ExtensionDescription,
    ) -> Result<GeyserExtensionContainer, ExtensionError> {
        if !path.exists() {
            return Err(ExtensionError::InvalidExtension(format!(
                "{} does not exist",
                path.display()
            )));
        }

        let parent = path.parent().unwrap_or(Path::new("."));

        // Handle old data folder naming (name -> id migration)
        let old_data_folder = parent.join(description.name());
        let data_folder = parent.join(description.id());

        if old_data_folder.exists()
            && old_data_folder.is_dir()
            && old_data_folder != data_folder
        {
            if let Err(e) = fs::rename(&old_data_folder, &data_folder) {
                return Err(ExtensionError::InvalidExtension(format!(
                    "Failed to move data folder for extension {}: {}",
                    description.name(),
                    e
                )));
            }
        }

        // Create data folder if it doesn't exist
        if !data_folder.exists() {
            fs::create_dir_all(&data_folder)?;
        }

        if data_folder.exists() && !data_folder.is_dir() {
            return Err(ExtensionError::InvalidExtension(format!(
                "The folder {} is not a directory and is the data folder for extension {}",
                data_folder.display(),
                description.name()
            )));
        }

        let logger = ExtensionLogger::new(description.id());
        let event_bus = Arc::new(ExtensionEventBus::new());

        // Create extension instance from the extension descriptor.
        // Note: Java Geyser loads extensions from JAR files with class loading.
        // In Rust, extensions could be implemented via:
        // 1. Native dynamic libraries (.so/.dll/.dylib) with libloading
        // 2. WASM plugins with wasmtime/wasmer
        // 3. Compile-time static registration (current approach)
        // Currently using a basic extension wrapper that reads extension metadata.
        let extension = Box::new(PlaceholderExtension::new(
            data_folder.clone(),
            description.clone(),
            logger.clone(),
            event_bus.clone(),
        ));

        Ok(GeyserExtensionContainer::new(
            extension,
            data_folder,
            description,
            logger,
            event_bus,
        ))
    }

    /// Read extension description from an extension archive or directory
    pub fn extension_description(&self, path: &Path) -> Result<ExtensionDescription, ExtensionError> {
        if path.is_dir() {
            // Load from directory
            let extension_yml = path.join("extension.yml");
            if !extension_yml.exists() {
                return Err(ExtensionError::InvalidExtension(format!(
                    "extension.yml not found in {}",
                    path.display()
                )));
            }
            let file = File::open(&extension_yml)?;
            let reader = BufReader::new(file);
            Ok(ExtensionDescription::from_yaml(reader)?)
        } else {
            // Load from ZIP archive
            let file = File::open(path)?;
            let mut archive = ZipArchive::new(file)?;

            let mut extension_yml = archive.by_name("extension.yml").map_err(|_| {
                ExtensionError::InvalidExtension(format!(
                    "extension.yml not found in {}",
                    path.display()
                ))
            })?;

            let mut contents = String::new();
            extension_yml.read_to_string(&mut contents)?;
            Ok(ExtensionDescription::from_yaml_str(&contents)?)
        }
    }

    /// Get the extension filter pattern
    pub fn extension_filter(&self) -> &Regex {
        &EXTENSION_FILTER
    }

    /// Check API version compatibility
    fn check_api_compatibility(
        &self,
        description: &ExtensionDescription,
    ) -> Result<(), ExtensionError> {
        let (human, major, minor) = self.api_version;

        // Check if extension's API version is compatible
        let ext_human = description.human_api_version();
        let ext_major = description.major_api_version();
        let ext_minor = description.minor_api_version();

        // Human version must match
        if ext_human != human {
            // Allow legacy API version 1.x.x with a warning
            if ext_human == 1 {
                tracing::warn!(
                    "Extension {} uses legacy Base API version {}, please update to Geyser API",
                    description.name(),
                    description.api_version()
                );
                return Ok(());
            }
            return Err(ExtensionError::ApiVersionMismatch(
                description.api_version(),
                format!("{}.{}.{}", human, major, minor),
            ));
        }

        // Major version: extension cannot require newer major version
        if ext_major > major {
            return Err(ExtensionError::ApiVersionMismatch(
                description.api_version(),
                format!("{}.{}.{}", human, major, minor),
            ));
        }

        // Minor version: extension cannot require newer minor version within same major
        if ext_major == major && ext_minor > minor {
            return Err(ExtensionError::ApiVersionMismatch(
                description.api_version(),
                format!("{}.{}.{}", human, major, minor),
            ));
        }

        Ok(())
    }

    /// Load all extensions from the extensions directory
    /// Returns a tuple of (loaded extension descriptions, errors)
    pub fn load_all_extensions(
        &self,
    ) -> (Vec<(String, ExtensionDescription)>, Vec<ExtensionError>) {
        let mut errors = Vec::new();
        let mut loaded = Vec::new();

        // Create extensions directory if it doesn't exist
        if let Err(e) = fs::create_dir_all(&self.extensions_directory) {
            errors.push(ExtensionError::IoError(e));
            return (loaded, errors);
        }

        // Step 1: Handle update directory
        let update_directory = self.extensions_directory.join("update");
        if update_directory.is_dir() {
            if let Err(e) = self.process_updates(&update_directory) {
                tracing::error!("Failed to process extension updates: {}", e);
            }
        }

        // Step 2: Collect all extension descriptions
        let mut descriptions: HashMap<String, ExtensionDescription> = HashMap::new();
        let mut extension_paths: HashMap<String, PathBuf> = HashMap::new();

        match self.scan_extensions_directory() {
            Ok(entries) => {
                for (path, description) in entries {
                    let id = description.id().to_string();
                    descriptions.insert(id.clone(), description);
                    extension_paths.insert(id, path);
                }
            }
            Err(e) => {
                errors.push(e);
                return (loaded, errors);
            }
        }

        // Step 3: Build dependency graph and resolve load order
        let load_order = match self.resolve_load_order(&descriptions) {
            Ok(order) => order,
            Err(e) => {
                errors.push(e);
                return (loaded, errors);
            }
        };

        // Step 4: Load extensions in order
        let mut loaded_extensions: HashMap<String, GeyserExtensionContainer> = HashMap::new();

        for id in load_order {
            let Some(path) = extension_paths.get(&id) else {
                continue;
            };
            let Some(description) = descriptions.remove(&id) else {
                continue;
            };

            // Check API version compatibility
            if let Err(e) = self.check_api_compatibility(&description) {
                tracing::error!(
                    "Extension {} failed API version check: {}",
                    description.name(),
                    e
                );
                errors.push(e);
                continue;
            }

            // Load the extension
            match self.load_extension(path, description.clone()) {
                Ok(container) => {
                    tracing::debug!("Loaded extension {} from {}", description.name(), path.display());
                    loaded.push((id.clone(), description));
                    loaded_extensions.insert(id.clone(), container);
                }
                Err(e) => {
                    tracing::error!(
                        "Failed to load extension {} from {}: {}",
                        description.name(),
                        path.display(),
                        e
                    );
                    errors.push(e);
                }
            }
        }

        // Step 5: Store in our containers map
        for (id, container) in loaded_extensions {
            self.extension_containers.write().insert(id, container);
        }

        (loaded, errors)
    }

    /// Scan the extensions directory and collect valid extension entries
    fn scan_extensions_directory(
        &self,
    ) -> Result<Vec<(PathBuf, ExtensionDescription)>, ExtensionError> {
        let mut entries = Vec::new();

        let dir_entries = fs::read_dir(&self.extensions_directory)?;

        for entry in dir_entries.flatten() {
            let path = entry.path();

            // Skip directories that aren't extension directories
            if path.is_dir() {
                let extension_yml = path.join("extension.yml");
                if !extension_yml.exists() {
                    continue;
                }
            } else {
                // Only look at files that match the extension filter
                let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if !EXTENSION_FILTER.is_match(file_name) {
                    continue;
                }
            }

            match self.extension_description(&path) {
                Ok(description) => {
                    entries.push((path, description));
                }
                Err(e) => {
                    tracing::warn!(
                        "Failed to load extension description from {}: {}",
                        path.display(),
                        e
                    );
                }
            }
        }

        Ok(entries)
    }

    /// Resolve extension load order using topological sort
    fn resolve_load_order(
        &self,
        descriptions: &HashMap<String, ExtensionDescription>,
    ) -> Result<Vec<String>, ExtensionError> {
        // Build dependency graph
        // For LoadOrder::Before: dependency -> extension (dependency loads first)
        // For LoadOrder::After: extension -> dependency (extension loads first)
        let mut graph: HashMap<String, Vec<String>> = HashMap::new();

        // Initialize graph with all extensions
        for id in descriptions.keys() {
            graph.entry(id.clone()).or_default();
        }

        // Add edges based on dependencies
        for (id, description) in descriptions {
            for (dep_id, dep_config) in description.dependencies() {
                // Skip dependencies that aren't loaded
                if !descriptions.contains_key(dep_id) {
                    if dep_config.required {
                        return Err(ExtensionError::MissingDependency(format!(
                            "Extension {} requires missing dependency {}",
                            id, dep_id
                        )));
                    }
                    continue;
                }

                // Check if extension can use dependencies
                if !description.can_use_dependencies() {
                    return Err(ExtensionError::CannotUseDependencies(
                        description.api_version(),
                    ));
                }

                // Add edge based on load order
                match dep_config.load {
                    LoadOrder::Before => {
                        // Dependency should load before this extension
                        // Edge: dep_id -> id
                        graph.entry(dep_id.clone()).or_default().push(id.clone());
                    }
                    LoadOrder::After => {
                        // This extension should load before the dependency
                        // Edge: id -> dep_id
                        graph.entry(id.clone()).or_default().push(dep_id.clone());
                    }
                }
            }
        }

        // Topological sort using DFS
        let mut visited: HashSet<String> = HashSet::new();
        let mut visiting: HashSet<String> = HashSet::new();
        let mut order: Vec<String> = Vec::new();

        fn visit(
            node: &str,
            graph: &HashMap<String, Vec<String>>,
            visited: &mut HashSet<String>,
            visiting: &mut HashSet<String>,
            order: &mut Vec<String>,
        ) -> Result<(), ExtensionError> {
            if visiting.contains(node) {
                // Cycle detected
                return Err(ExtensionError::CyclicalDependency(
                    node.to_string(),
                    "unknown".to_string(),
                ));
            }

            if visited.contains(node) {
                return Ok(());
            }

            visiting.insert(node.to_string());

            if let Some(neighbors) = graph.get(node) {
                for neighbor in neighbors {
                    visit(neighbor, graph, visited, visiting, order)?;
                }
            }

            visiting.remove(node);
            visited.insert(node.to_string());
            order.push(node.to_string());

            Ok(())
        }

        for id in descriptions.keys() {
            if !visited.contains(id) {
                visit(id, &graph, &mut visited, &mut visiting, &mut order)?;
            }
        }

        // Reverse to get correct order (dependencies first)
        order.reverse();

        Ok(order)
    }

    /// Process the update directory and replace old extensions with updates
    fn process_updates(&self, update_directory: &Path) -> Result<(), ExtensionError> {
        // Collect existing extension files by ID
        let mut existing_files: HashMap<String, Vec<PathBuf>> = HashMap::new();

        for (path, description) in self.scan_extensions_directory()? {
            existing_files
                .entry(description.id().to_string())
                .or_default()
                .push(path);
        }

        // Process updates
        let update_entries = fs::read_dir(update_directory)?;

        for entry in update_entries.flatten() {
            let path = entry.path();

            if path.is_dir() {
                continue;
            }

            let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !EXTENSION_FILTER.is_match(file_name) {
                continue;
            }

            match self.extension_description(&path) {
                Ok(description) => {
                    // Remove old extension files
                    if let Some(old_files) = existing_files.get(description.id()) {
                        for old_file in old_files {
                            if let Err(e) = fs::remove_file(old_file) {
                                tracing::warn!(
                                    "Failed to remove old extension file {}: {}",
                                    old_file.display(),
                                    e
                                );
                            }
                        }
                    }

                    // Move updated extension to extensions directory
                    let new_path = self.extensions_directory.join(
                        path.file_name().unwrap_or_default(),
                    );
                    if let Err(e) = fs::rename(&path, &new_path) {
                        tracing::error!(
                            "Failed to install extension update {}: {}",
                            path.display(),
                            e
                        );
                    } else {
                        tracing::info!(
                            "Updated extension {} to {}",
                            description.name(),
                            description.version()
                        );
                    }
                }
                Err(e) => {
                    tracing::warn!(
                        "Failed to process extension update {}: {}",
                        path.display(),
                        e
                    );
                }
            }
        }

        Ok(())
    }

    /// Check if an extension is enabled
    pub fn is_enabled(&self, extension_id: &str) -> bool {
        self.extension_containers
            .read()
            .get(extension_id)
            .map(|c| c.is_enabled())
            .unwrap_or(false)
    }

    /// Set extension enabled state
    pub fn set_enabled(&self, extension_id: &str, enabled: bool) {
        if let Some(container) = self.extension_containers.write().get_mut(extension_id) {
            container.set_enabled(enabled);
        }
    }

    /// Get extension container by ID
    pub fn get_container(&self, extension_id: &str) -> Option<ExtensionDescription> {
        self.extension_containers
            .read()
            .get(extension_id)
            .map(|c| c.description().clone())
    }
}

impl Default for GeyserExtensionLoader {
    fn default() -> Self {
        Self::new(PathBuf::from("extensions"))
    }
}

/// Placeholder extension implementation used when native loading is not available
struct PlaceholderExtension {
    enabled: bool,
    data_folder: PathBuf,
    description: ExtensionDescription,
    logger: ExtensionLogger,
    event_bus: Arc<ExtensionEventBus>,
}

impl PlaceholderExtension {
    fn new(
        data_folder: PathBuf,
        description: ExtensionDescription,
        logger: ExtensionLogger,
        event_bus: Arc<ExtensionEventBus>,
    ) -> Self {
        Self {
            enabled: false,
            data_folder,
            description,
            logger,
            event_bus,
        }
    }
}

impl Extension for PlaceholderExtension {
    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn data_folder(&self) -> PathBuf {
        self.data_folder.clone()
    }

    fn event_bus(&self) -> Arc<ExtensionEventBus> {
        self.event_bus.clone()
    }

    fn extension_manager(&self) -> Arc<dyn super::traits::ExtensionManagerRef> {
        struct DummyManager;
        impl super::traits::ExtensionManagerRef for DummyManager {
            fn extension_loader(&self) -> Option<Arc<dyn super::loader::ExtensionLoader>> {
                None
            }
        }
        Arc::new(DummyManager)
    }

    fn description(&self) -> &ExtensionDescription {
        &self.description
    }

    fn logger(&self) -> &ExtensionLogger {
        &self.logger
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::tempdir;

    fn create_test_extension_yml(dir: &Path, id: &str, name: &str) -> PathBuf {
        let ext_dir = dir.join(id);
        fs::create_dir_all(&ext_dir).unwrap();

        let yml_path = ext_dir.join("extension.yml");
        let mut file = File::create(&yml_path).unwrap();
        writeln!(
            file,
            r#"id: {}
name: {}
main: test_main
api: "2.9.0"
version: "1.0.0"
"#,
            id, name
        )
        .unwrap();

        ext_dir
    }

    #[test]
    fn test_load_extension_description() {
        let dir = tempdir().unwrap();
        let ext_dir = create_test_extension_yml(dir.path(), "test-ext", "Test-Ext");

        let loader = GeyserExtensionLoader::new(dir.path().to_path_buf());
        let description = loader.extension_description(&ext_dir).unwrap();

        assert_eq!(description.id(), "test-ext");
        assert_eq!(description.name(), "Test-Ext");
        assert_eq!(description.api_version(), "2.9.0");
    }

    #[test]
    fn test_resolve_load_order_no_deps() {
        let mut descriptions = HashMap::new();
        descriptions.insert(
            "ext-a".to_string(),
            ExtensionDescription::new("ext-a", "1.0.0", "Ext-A"),
        );
        descriptions.insert(
            "ext-b".to_string(),
            ExtensionDescription::new("ext-b", "1.0.0", "Ext-B"),
        );

        let loader = GeyserExtensionLoader::default();
        let order = loader.resolve_load_order(&descriptions).unwrap();

        assert_eq!(order.len(), 2);
        assert!(order.contains(&"ext-a".to_string()));
        assert!(order.contains(&"ext-b".to_string()));
    }

    #[test]
    fn test_api_version_compatibility() {
        let loader = GeyserExtensionLoader::default();

        // Compatible version
        let desc = ExtensionDescription::new("test", "1.0.0", "Test");
        assert!(loader.check_api_compatibility(&desc).is_ok());

        // Version with higher major should fail
        let desc = super::super::description::ExtensionDescriptionBuilder::new()
            .id("test")
            .name("Test")
            .version("1.0.0")
            .api_version("2.10.0")
            .build()
            .unwrap();
        assert!(loader.check_api_compatibility(&desc).is_err());
    }
}
