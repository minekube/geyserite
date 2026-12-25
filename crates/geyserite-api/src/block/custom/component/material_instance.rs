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
    ambient_occlusion_exponent: f32,
    isotropic: bool,
    texture_variation: bool,
    alpha_masked_tint: bool,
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

    /// Gets the exponent for the ambient occlusion after lighting, from 0 to 10. There is none
    /// with 0, and 1 is how strong it normally is.
    pub fn ambient_occlusion_exponent(&self) -> f32 {
        self.ambient_occlusion_exponent
    }

    /// Gets if the textures of the faces are randomly rotated by the position of the block
    pub fn isotropic(&self) -> bool {
        self.isotropic
    }

    /// Gets if the texture can have variations
    pub fn texture_variation(&self) -> bool {
        self.texture_variation
    }

    /// Gets if the alpha of the texture says where the block is tinted
    pub fn alpha_masked_tint(&self) -> bool {
        self.alpha_masked_tint
    }
}

/// Builder for MaterialInstance
#[derive(Debug, Default)]
pub struct MaterialInstanceBuilder {
    texture: Option<String>,
    render_method: Option<String>,
    tint_method: Option<String>,
    face_dimming: bool,
    ambient_occlusion_exponent: f32,
    isotropic: bool,
    texture_variation: bool,
    alpha_masked_tint: bool,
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

    /// Set the exponent for the ambient occlusion after lighting, from 0 to 10
    pub fn ambient_occlusion_exponent(mut self, exponent: f32) -> Result<Self, String> {
        if !(0.0..=10.0).contains(&exponent) {
            return Err("Ambient occlusion exponent must be between 0.0 and 10.0 inclusive".to_string());
        }
        self.ambient_occlusion_exponent = exponent;
        Ok(self)
    }

    /// Set if the textures of the faces are randomly rotated by the position of the block
    pub fn isotropic(mut self, isotropic: bool) -> Self {
        self.isotropic = isotropic;
        self
    }

    /// Set if the texture can have variations
    pub fn texture_variation(mut self, texture_variation: bool) -> Self {
        self.texture_variation = texture_variation;
        self
    }

    /// Set if the alpha of the texture says where the block is tinted
    pub fn alpha_masked_tint(mut self, alpha_masked_tint: bool) -> Self {
        self.alpha_masked_tint = alpha_masked_tint;
        self
    }

    /// Build the MaterialInstance
    pub fn build(self) -> MaterialInstance {
        MaterialInstance {
            texture: self.texture,
            render_method: self.render_method,
            tint_method: self.tint_method,
            face_dimming: self.face_dimming,
            ambient_occlusion_exponent: self.ambient_occlusion_exponent,
            isotropic: self.isotropic,
            texture_variation: self.texture_variation,
            alpha_masked_tint: self.alpha_masked_tint,
        }
    }
}
