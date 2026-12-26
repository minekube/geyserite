//! Extension description
//!
//! Ported from:
//! - org/geysermc/geyser/api/extension/ExtensionDescription.java
//! - org/geysermc/geyser/extension/GeyserExtensionDescription.java
//!
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/extension/GeyserExtensionDescription.java

use regex::Regex;
use serde::Deserialize;
use std::collections::HashMap;
use std::io::Read;
use std::sync::LazyLock;
use thiserror::Error;

/// Pattern for valid extension IDs: lowercase letters, numbers, hyphens, underscores
static ID_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z][a-z0-9\-_]{0,63}$").expect("a valid pattern"));

/// Pattern for valid extension names
static NAME_PATTERN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z_.\-]+$").expect("a valid pattern"));

/// Pattern for API version format (e.g., "2.9.0")
static API_VERSION_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\d+\.\d+\.\d+$").expect("a valid pattern"));

/// Error type for invalid extension descriptions
#[derive(Debug, Error)]
pub enum InvalidDescriptionError {
    #[error("YAML parsing error: {0}")]
    YamlError(#[from] serde_yaml::Error),
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
    #[error("Missing required field: {0}")]
    MissingField(&'static str),
    #[error("Invalid extension id, must match: {0}")]
    InvalidId(String),
    #[error("Invalid extension name, must match: {0}")]
    InvalidName(String),
    #[error("Invalid API version format: {0}")]
    InvalidApiVersion(String),
}

/// Load order for extension dependencies
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum LoadOrder {
    /// Dependency should load before this extension
    #[default]
    Before,
    /// Dependency should load after this extension
    After,
}

/// Extension dependency configuration
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Dependency {
    /// Whether this dependency is required
    pub required: bool,
    /// When this dependency should load relative to the extension
    pub load: LoadOrder,
}

impl Default for Dependency {
    fn default() -> Self {
        Self {
            required: true,
            load: LoadOrder::Before,
        }
    }
}

/// YAML source structure for parsing extension.yml
#[derive(Debug, Deserialize)]
struct ExtensionYamlSource {
    id: Option<String>,
    name: Option<String>,
    main: Option<String>,
    api: Option<String>,
    version: Option<String>,
    author: Option<String>,
    authors: Option<Vec<String>>,
    #[serde(default)]
    dependencies: HashMap<String, Dependency>,
}

/// Description of an extension
///
/// Ported from:
/// - org/geysermc/geyser/api/extension/ExtensionDescription.java
/// - org/geysermc/geyser/extension/GeyserExtensionDescription.java
#[derive(Debug, Clone)]
pub struct ExtensionDescription {
    /// The unique identifier of the extension
    id: String,
    /// The name of the extension
    name: String,
    /// The version of the extension
    version: String,
    /// The main entry point (class name for Java, symbol name for native)
    main: String,
    /// Human-readable API version (first number)
    human_api_version: u32,
    /// Major API version (second number)
    major_api_version: u32,
    /// Minor API version (third number)
    minor_api_version: u32,
    /// The authors of the extension
    authors: Vec<String>,
    /// Dependencies on other extensions
    dependencies: HashMap<String, Dependency>,
}

impl ExtensionDescription {
    /// Create a new extension description with basic fields
    pub fn new(id: impl Into<String>, version: impl Into<String>, name: impl Into<String>) -> Self {
        let id_str = id.into();
        Self {
            name: name.into(),
            version: version.into(),
            main: String::new(),
            human_api_version: 2,
            major_api_version: 9,
            minor_api_version: 0,
            authors: Vec::new(),
            dependencies: HashMap::new(),
            id: id_str,
        }
    }

    /// Parse an extension description from a YAML reader (extension.yml)
    pub fn from_yaml<R: Read>(reader: R) -> Result<Self, InvalidDescriptionError> {
        let source: ExtensionYamlSource = serde_yaml::from_reader(reader)?;

        // Validate required fields
        let id = source
            .id
            .ok_or(InvalidDescriptionError::MissingField("id"))?;
        if !ID_PATTERN.is_match(&id) {
            return Err(InvalidDescriptionError::InvalidId(ID_PATTERN.to_string()));
        }

        let name = source
            .name
            .ok_or(InvalidDescriptionError::MissingField("name"))?;
        if !NAME_PATTERN.is_match(&name) {
            return Err(InvalidDescriptionError::InvalidName(NAME_PATTERN.to_string()));
        }

        let version = source
            .version
            .unwrap_or_else(|| "1.0.0".to_string());
        let main = source
            .main
            .ok_or(InvalidDescriptionError::MissingField("main"))?;

        let api = source
            .api
            .ok_or(InvalidDescriptionError::MissingField("api"))?;
        if !API_VERSION_PATTERN.is_match(&api) {
            return Err(InvalidDescriptionError::InvalidApiVersion(api));
        }

        // Digits can still make a number that is too large
        let numbers: Result<Vec<u32>, _> = api.split('.').map(str::parse).collect();
        let Ok([human_api_version, major_api_version, minor_api_version]) = numbers.as_deref() else {
            return Err(InvalidDescriptionError::InvalidApiVersion(api));
        };

        // Collect authors
        let mut authors = Vec::new();
        if let Some(author) = source.author {
            authors.push(author);
        }
        if let Some(more_authors) = source.authors {
            authors.extend(more_authors);
        }

        Ok(Self {
            id,
            name,
            version,
            main,
            human_api_version: *human_api_version,
            major_api_version: *major_api_version,
            minor_api_version: *minor_api_version,
            authors,
            dependencies: source.dependencies,
        })
    }

    /// Parse an extension description from YAML string
    pub fn from_yaml_str(yaml: &str) -> Result<Self, InvalidDescriptionError> {
        Self::from_yaml(yaml.as_bytes())
    }

    /// Get the unique identifier
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Get the extension name
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Get the extension version
    pub fn version(&self) -> &str {
        &self.version
    }

    /// Get the main entry point
    pub fn main(&self) -> &str {
        &self.main
    }

    /// Get the authors
    pub fn authors(&self) -> &[String] {
        &self.authors
    }

    /// Get the human-readable API version (first number)
    pub fn human_api_version(&self) -> u32 {
        self.human_api_version
    }

    /// Get the major API version (second number)
    pub fn major_api_version(&self) -> u32 {
        self.major_api_version
    }

    /// Get the minor API version (third number)
    pub fn minor_api_version(&self) -> u32 {
        self.minor_api_version
    }

    /// Get the full API version string
    pub fn api_version(&self) -> String {
        format!(
            "{}.{}.{}",
            self.human_api_version, self.major_api_version, self.minor_api_version
        )
    }

    /// Get the dependencies
    pub fn dependencies(&self) -> &HashMap<String, Dependency> {
        &self.dependencies
    }

    /// Check if this extension can use dependencies (requires API version 2.9.0+)
    pub fn can_use_dependencies(&self) -> bool {
        self.human_api_version >= 2 && self.major_api_version >= 9
    }
}

/// Builder for ExtensionDescription
#[derive(Debug, Default)]
pub struct ExtensionDescriptionBuilder {
    id: Option<String>,
    name: Option<String>,
    version: Option<String>,
    main: Option<String>,
    authors: Vec<String>,
    human_api_version: u32,
    major_api_version: u32,
    minor_api_version: u32,
    dependencies: HashMap<String, Dependency>,
}

impl ExtensionDescriptionBuilder {
    /// Create a new builder
    pub fn new() -> Self {
        Self {
            human_api_version: 2,
            major_api_version: 9,
            minor_api_version: 0,
            ..Default::default()
        }
    }

    /// Set the ID
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Set the name
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Set the version
    pub fn version(mut self, version: impl Into<String>) -> Self {
        self.version = Some(version.into());
        self
    }

    /// Set the main entry point
    pub fn main(mut self, main: impl Into<String>) -> Self {
        self.main = Some(main.into());
        self
    }

    /// Add an author
    pub fn author(mut self, author: impl Into<String>) -> Self {
        self.authors.push(author.into());
        self
    }

    /// Set all authors
    pub fn authors(mut self, authors: Vec<String>) -> Self {
        self.authors = authors;
        self
    }

    /// Set the API version (e.g., "2.9.0")
    pub fn api_version(mut self, api_version: &str) -> Self {
        let parts: Vec<&str> = api_version.split('.').collect();
        if parts.len() == 3 {
            self.human_api_version = parts[0].parse().unwrap_or(2);
            self.major_api_version = parts[1].parse().unwrap_or(9);
            self.minor_api_version = parts[2].parse().unwrap_or(0);
        }
        self
    }

    /// Add a dependency
    pub fn dependency(mut self, id: impl Into<String>, dependency: Dependency) -> Self {
        self.dependencies.insert(id.into(), dependency);
        self
    }

    /// Build the ExtensionDescription
    pub fn build(self) -> Option<ExtensionDescription> {
        Some(ExtensionDescription {
            id: self.id.clone()?,
            name: self.name.unwrap_or_else(|| self.id.clone().unwrap_or_default()),
            version: self.version?,
            main: self.main.unwrap_or_default(),
            human_api_version: self.human_api_version,
            major_api_version: self.major_api_version,
            minor_api_version: self.minor_api_version,
            authors: self.authors,
            dependencies: self.dependencies,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extension_description() {
        let desc = ExtensionDescription::new("test-ext", "1.0.0", "Test-Extension");
        assert_eq!(desc.id(), "test-ext");
        assert_eq!(desc.name(), "Test-Extension");
        assert_eq!(desc.version(), "1.0.0");
    }

    #[test]
    fn test_builder() {
        let desc = ExtensionDescriptionBuilder::new()
            .id("my-ext")
            .name("My-Extension")
            .version("2.0.0")
            .author("Test Author")
            .api_version("2.9.0")
            .build()
            .unwrap();

        assert_eq!(desc.id(), "my-ext");
        assert_eq!(desc.name(), "My-Extension");
        assert_eq!(desc.authors(), &["Test Author".to_string()]);
        assert_eq!(desc.api_version(), "2.9.0");
    }

    #[test]
    fn test_from_yaml() {
        let yaml = r#"
id: test-extension
name: Test-Extension
main: geyserite_extension_create
api: "2.9.0"
version: "1.0.0"
author: "Test Author"
"#;
        let desc = ExtensionDescription::from_yaml_str(yaml).unwrap();
        assert_eq!(desc.id(), "test-extension");
        assert_eq!(desc.name(), "Test-Extension");
        assert_eq!(desc.main(), "geyserite_extension_create");
        assert_eq!(desc.human_api_version(), 2);
        assert_eq!(desc.major_api_version(), 9);
        assert_eq!(desc.minor_api_version(), 0);
    }

    #[test]
    fn test_from_yaml_with_dependencies() {
        let yaml = r#"
id: my-extension
name: My-Extension
main: geyserite_extension_create
api: "2.9.0"
version: "1.0.0"
dependencies:
  other-ext:
    required: true
    load: BEFORE
  optional-ext:
    required: false
    load: AFTER
"#;
        let desc = ExtensionDescription::from_yaml_str(yaml).unwrap();
        assert_eq!(desc.dependencies().len(), 2);
        assert!(desc.dependencies().get("other-ext").unwrap().required);
        assert_eq!(
            desc.dependencies().get("other-ext").unwrap().load,
            LoadOrder::Before
        );
        assert!(!desc.dependencies().get("optional-ext").unwrap().required);
        assert_eq!(
            desc.dependencies().get("optional-ext").unwrap().load,
            LoadOrder::After
        );
    }

    #[test]
    fn test_invalid_id() {
        let yaml = r#"
id: Invalid-ID
name: Test
main: test
api: "2.9.0"
"#;
        let result = ExtensionDescription::from_yaml_str(yaml);
        assert!(result.is_err());
    }

    #[test]
    fn test_invalid_api_version() {
        let yaml = r#"
id: test
name: Test
main: test
api: "invalid"
"#;
        let result = ExtensionDescription::from_yaml_str(yaml);
        assert!(result.is_err());
    }

    #[test]
    fn an_api_version_with_a_huge_number_is_invalid() {
        for version in ["99999999999.0.0", "2.9.4294967296", "٢.٩.٠"] {
            let yaml = format!("id: test\nname: Test\nmain: test\napi: \"{version}\"");
            let error = ExtensionDescription::from_yaml_str(&yaml).unwrap_err();
            assert!(matches!(error, InvalidDescriptionError::InvalidApiVersion(it) if it == version));
        }
    }
}
