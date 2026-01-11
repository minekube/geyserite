//! Geometry component for custom blocks
//!
//! Ported from: org/geysermc/geyser/api/block/custom/component/GeometryComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/component/GeometryComponent.java

use std::collections::HashMap;

/// This trait is used to store data for a geometry component.
///
/// Ported from: org/geysermc/geyser/api/block/custom/component/GeometryComponent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/component/GeometryComponent.java
pub trait GeometryComponent: Send + Sync {
    /// Gets the identifier of the geometry
    ///
    /// # Returns
    /// The identifier of the geometry
    fn identifier(&self) -> &str;

    /// Gets the bone visibility of the geometry
    ///
    /// # Returns
    /// The bone visibility of the geometry
    fn bone_visibility(&self) -> Option<&HashMap<String, String>>;
}

/// Builder for creating GeometryComponent instances
pub trait GeometryComponentBuilder: Send + Sync {
    /// Set the identifier of the geometry
    fn identifier(self, identifier: String) -> Self
    where
        Self: Sized;

    /// Set the bone visibility of the geometry
    fn bone_visibility(self, bone_visibility: Option<HashMap<String, String>>) -> Self
    where
        Self: Sized;

    /// Build the GeometryComponent
    fn build(self) -> Box<dyn GeometryComponent>
    where
        Self: Sized;
}
