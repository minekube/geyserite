//! Geometry component for custom blocks
//!
//! Ported from: org/geysermc/geyser/api/block/custom/component/GeometryComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/component/GeometryComponent.java

use std::collections::HashMap;

/// Geometry component for custom blocks
///
/// This is a concrete type (not a trait) to allow storage in collections.
///
/// Ported from: org/geysermc/geyser/api/block/custom/component/GeometryComponent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/component/GeometryComponent.java
#[derive(Debug, Clone)]
pub struct GeometryComponent {
    identifier: String,
    bone_visibility: Option<HashMap<String, String>>,
}

impl GeometryComponent {
    /// Create a new GeometryComponent
    pub fn new(identifier: String, bone_visibility: Option<HashMap<String, String>>) -> Self {
        Self {
            identifier,
            bone_visibility,
        }
    }

    /// Gets the identifier of the geometry
    pub fn identifier(&self) -> &str {
        &self.identifier
    }

    /// Gets the bone visibility of the geometry
    pub fn bone_visibility(&self) -> Option<&HashMap<String, String>> {
        self.bone_visibility.as_ref()
    }

    /// Create a new builder
    pub fn builder() -> GeometryComponentBuilder {
        GeometryComponentBuilder::default()
    }
}

/// Builder for creating GeometryComponent instances
#[derive(Debug, Default)]
pub struct GeometryComponentBuilder {
    identifier: Option<String>,
    bone_visibility: Option<HashMap<String, String>>,
}

impl GeometryComponentBuilder {
    /// Set the identifier of the geometry
    pub fn identifier(mut self, identifier: String) -> Self {
        self.identifier = Some(identifier);
        self
    }

    /// Set the bone visibility of the geometry
    pub fn bone_visibility(mut self, bone_visibility: Option<HashMap<String, String>>) -> Self {
        self.bone_visibility = bone_visibility;
        self
    }

    /// Build the GeometryComponent
    pub fn build(self) -> GeometryComponent {
        GeometryComponent {
            identifier: self.identifier.unwrap_or_default(),
            bone_visibility: self.bone_visibility,
        }
    }
}
