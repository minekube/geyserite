//! Material instance for custom block rendering
//!
//! Ported from: org/geysermc/geyser/api/block/custom/component/MaterialInstance.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/block/custom/component/MaterialInstance.java

/// Material instance for custom block rendering
///
/// Defines texture, render method, and rendering properties for a custom block.
/// This is a concrete type (not a trait) to allow storage in collections.
#[derive(Debug, Clone)]
pub struct MaterialInstance {
    texture: Option<String>,
    render_method: Option<String>,
    tint_method: Option<String>,
    face_dimming: bool,
    ambient_occlusion: bool,
    isotropic: bool,
}

impl MaterialInstance {
    /// Create a new builder
    pub fn builder() -> MaterialInstanceBuilder {
        MaterialInstanceBuilder::default()
    }

    /// Gets the texture of the block
    pub fn texture(&self) -> Option<&str> {
        self.texture.as_deref()
    }

    /// Gets the render method of the block
    pub fn render_method(&self) -> Option<&str> {
        self.render_method.as_deref()
    }

    /// Gets the tint method of the block
    pub fn tint_method(&self) -> Option<&str> {
        self.tint_method.as_deref()
    }

    /// Gets if the block should be dimmed on certain faces
    pub fn face_dimming(&self) -> bool {
        self.face_dimming
    }

    /// Gets if the block should have ambient occlusion
    pub fn ambient_occlusion(&self) -> bool {
        self.ambient_occlusion
    }

    /// Gets if the block is isotropic
    pub fn isotropic(&self) -> bool {
        self.isotropic
    }
}

/// Builder for MaterialInstance
#[derive(Debug, Default)]
pub struct MaterialInstanceBuilder {
    texture: Option<String>,
    render_method: Option<String>,
    tint_method: Option<String>,
    face_dimming: bool,
    ambient_occlusion: bool,
    isotropic: bool,
}

impl MaterialInstanceBuilder {
    /// Set the texture
    pub fn texture(mut self, texture: Option<String>) -> Self {
        self.texture = texture;
        self
    }

    /// Set the render method
    pub fn render_method(mut self, render_method: Option<String>) -> Self {
        self.render_method = render_method;
        self
    }

    /// Set the tint method
    pub fn tint_method(mut self, tint_method: Option<String>) -> Self {
        self.tint_method = tint_method;
        self
    }

    /// Set face dimming
    pub fn face_dimming(mut self, face_dimming: bool) -> Self {
        self.face_dimming = face_dimming;
        self
    }

    /// Set ambient occlusion
    pub fn ambient_occlusion(mut self, ambient_occlusion: bool) -> Self {
        self.ambient_occlusion = ambient_occlusion;
        self
    }

    /// Set isotropic
    pub fn isotropic(mut self, isotropic: bool) -> Self {
        self.isotropic = isotropic;
        self
    }

    /// Build the MaterialInstance
    pub fn build(self) -> MaterialInstance {
        MaterialInstance {
            texture: self.texture,
            render_method: self.render_method,
            tint_method: self.tint_method,
            face_dimming: self.face_dimming,
            ambient_occlusion: self.ambient_occlusion,
            isotropic: self.isotropic,
        }
    }
}
