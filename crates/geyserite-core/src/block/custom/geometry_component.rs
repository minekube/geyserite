//! Geometry component for custom blocks
//!
//! Ported from: org/geysermc/geyser/api/block/custom/component/GeometryComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/component/GeometryComponent.java

use std::collections::HashMap;

/// Geometry component for custom blocks
///
/// This class is used to store data for a geometry component.
///
/// Ported from: org/geysermc/geyser/api/block/custom/component/GeometryComponent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/component/GeometryComponent.java
#[derive(Debug, Clone)]
pub struct GeometryComponent {
    /// The identifier of the geometry
    pub identifier: String,
    /// Bone visibility mappings (bone name -> condition/visibility)
    pub bone_visibility: Option<HashMap<String, String>>,
}

impl GeometryComponent {
    /// Create a new geometry component
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            bone_visibility: None,
        }
    }

    /// Create a new geometry component with bone visibility
    pub fn with_bone_visibility(
        identifier: impl Into<String>,
        bone_visibility: HashMap<String, String>,
    ) -> Self {
        Self {
            identifier: identifier.into(),
            bone_visibility: Some(bone_visibility),
        }
    }

    /// Get the identifier of the geometry
    pub fn identifier(&self) -> &str {
        &self.identifier
    }

    /// Get the bone visibility mappings
    pub fn bone_visibility(&self) -> Option<&HashMap<String, String>> {
        self.bone_visibility.as_ref()
    }

    /// Create a builder for GeometryComponent
    pub fn builder() -> GeometryComponentBuilder {
        GeometryComponentBuilder::default()
    }
}

/// Builder for GeometryComponent
#[derive(Debug, Default)]
pub struct GeometryComponentBuilder {
    identifier: Option<String>,
    bone_visibility: Option<HashMap<String, String>>,
}

impl GeometryComponentBuilder {
    /// Set the identifier
    pub fn identifier(mut self, identifier: impl Into<String>) -> Self {
        self.identifier = Some(identifier.into());
        self
    }

    /// Set the bone visibility
    pub fn bone_visibility(mut self, bone_visibility: HashMap<String, String>) -> Self {
        self.bone_visibility = Some(bone_visibility);
        self
    }

    /// Build the GeometryComponent
    pub fn build(self) -> Option<GeometryComponent> {
        Some(GeometryComponent {
            identifier: self.identifier?,
            bone_visibility: self.bone_visibility,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_geometry_component() {
        let component = GeometryComponent::new("geometry.custom_block");
        assert_eq!(component.identifier(), "geometry.custom_block");
        assert!(component.bone_visibility().is_none());
    }

    #[test]
    fn test_builder() {
        let mut visibility = HashMap::new();
        visibility.insert("bone1".to_string(), "true".to_string());

        let component = GeometryComponent::builder()
            .identifier("geometry.test")
            .bone_visibility(visibility)
            .build()
            .unwrap();

        assert_eq!(component.identifier(), "geometry.test");
        assert!(component.bone_visibility().is_some());
    }
}
