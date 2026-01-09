//! Extension description
//!
//! Ported from: org/geysermc/geyser/api/extension/ExtensionDescription.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/extension/ExtensionDescription.java

/// Description of an extension
///
/// Ported from: org/geysermc/geyser/api/extension/ExtensionDescription.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/extension/ExtensionDescription.java
#[derive(Debug, Clone)]
pub struct ExtensionDescription {
    /// The unique identifier of the extension
    id: String,
    /// The name of the extension
    name: String,
    /// The version of the extension
    version: String,
    /// The main class of the extension
    main: String,
    /// The authors of the extension
    authors: Vec<String>,
    /// The description of the extension
    description: String,
    /// The API version the extension targets
    api_version: String,
}

impl ExtensionDescription {
    /// Create a new extension description
    pub fn new(id: impl Into<String>, version: impl Into<String>, name: impl Into<String>) -> Self {
        let id_str = id.into();
        Self {
            name: name.into(),
            version: version.into(),
            main: String::new(),
            authors: Vec::new(),
            description: String::new(),
            api_version: String::new(),
            id: id_str,
        }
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

    /// Get the main class
    pub fn main(&self) -> &str {
        &self.main
    }

    /// Get the authors
    pub fn authors(&self) -> &[String] {
        &self.authors
    }

    /// Get the description
    pub fn description(&self) -> &str {
        &self.description
    }

    /// Get the API version
    pub fn api_version(&self) -> &str {
        &self.api_version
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
    description: Option<String>,
    api_version: Option<String>,
}

impl ExtensionDescriptionBuilder {
    /// Create a new builder
    pub fn new() -> Self {
        Self::default()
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

    /// Set the main class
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

    /// Set the description
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Set the API version
    pub fn api_version(mut self, api_version: impl Into<String>) -> Self {
        self.api_version = Some(api_version.into());
        self
    }

    /// Build the ExtensionDescription
    pub fn build(self) -> Option<ExtensionDescription> {
        Some(ExtensionDescription {
            id: self.id.clone()?,
            name: self.name.unwrap_or_else(|| self.id.clone().unwrap_or_default()),
            version: self.version?,
            main: self.main.unwrap_or_default(),
            authors: self.authors,
            description: self.description.unwrap_or_default(),
            api_version: self.api_version.unwrap_or_default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extension_description() {
        let desc = ExtensionDescription::new("test-ext", "1.0.0", "Test Extension");
        assert_eq!(desc.id(), "test-ext");
        assert_eq!(desc.name(), "Test Extension");
        assert_eq!(desc.version(), "1.0.0");
    }

    #[test]
    fn test_builder() {
        let desc = ExtensionDescriptionBuilder::new()
            .id("my-ext")
            .name("My Extension")
            .version("2.0.0")
            .author("Test Author")
            .description("A test extension")
            .build()
            .unwrap();

        assert_eq!(desc.id(), "my-ext");
        assert_eq!(desc.name(), "My Extension");
        assert_eq!(desc.authors(), &["Test Author".to_string()]);
    }
}
