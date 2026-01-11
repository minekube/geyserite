//! Geyser implementation of GeometryComponent
//!
//! Ported from: org/geysermc/geyser/level/block/GeyserGeometryComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/GeyserGeometryComponent.java

use std::collections::HashMap;
use geyserite_api::block::custom::component::{GeometryComponent, GeometryComponentBuilder};

/// Geyser implementation of GeometryComponent
///
/// Ported from: org/geysermc/geyser/level/block/GeyserGeometryComponent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/GeyserGeometryComponent.java
#[derive(Debug, Clone)]
pub struct GeyserGeometryComponent {
    identifier: String,
    bone_visibility: Option<HashMap<String, String>>,
}

impl GeyserGeometryComponent {
    /// Create a new GeyserGeometryComponent with the given identifier and bone visibility
    pub fn new(identifier: String, bone_visibility: Option<HashMap<String, String>>) -> Self {
        Self {
            identifier,
            bone_visibility,
        }
    }

    /// Create a new builder for GeyserGeometryComponent
    pub fn builder() -> Builder {
        Builder::new()
    }
}

impl GeometryComponent for GeyserGeometryComponent {
    fn identifier(&self) -> &str {
        &self.identifier
    }

    fn bone_visibility(&self) -> Option<&HashMap<String, String>> {
        self.bone_visibility.as_ref()
    }
}

/// Builder for GeyserGeometryComponent
///
/// Ported from: org/geysermc/geyser/level/block/GeyserGeometryComponent.Builder
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/GeyserGeometryComponent.java
#[derive(Debug, Default)]
pub struct Builder {
    identifier: Option<String>,
    bone_visibility: Option<HashMap<String, String>>,
}

impl Builder {
    /// Create a new builder
    pub fn new() -> Self {
        Self::default()
    }
}

impl GeometryComponentBuilder for Builder {
    fn identifier(mut self, identifier: String) -> Self {
        self.identifier = Some(identifier);
        self
    }

    fn bone_visibility(mut self, bone_visibility: Option<HashMap<String, String>>) -> Self {
        self.bone_visibility = bone_visibility;
        self
    }

    fn build(self) -> Box<dyn GeometryComponent> {
        Box::new(GeyserGeometryComponent {
            identifier: self.identifier.expect("identifier is required"),
            bone_visibility: self.bone_visibility,
        })
    }
}
