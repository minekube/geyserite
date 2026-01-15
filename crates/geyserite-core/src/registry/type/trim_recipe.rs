//! Trim recipe data
//!
//! Ported from: org/geysermc/geyser/registry/type/TrimRecipe.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/type/TrimRecipe.java

/// Represents an armor trim recipe (smithing template + material)
#[derive(Debug, Clone)]
pub struct TrimRecipe {
    pub base: String,
    pub addition: String,
    pub template: String,
    pub result_id: String,
}

impl TrimRecipe {
    pub fn new(
        base: impl Into<String>,
        addition: impl Into<String>,
        template: impl Into<String>,
    ) -> Self {
        Self {
            base: base.into(),
            addition: addition.into(),
            template: template.into(),
            result_id: String::new(),
        }
    }

    pub fn set_result_id(&mut self, result_id: impl Into<String>) {
        self.result_id = result_id.into();
    }

    pub fn get_base(&self) -> &str {
        &self.base
    }

    pub fn get_addition(&self) -> &str {
        &self.addition
    }

    pub fn get_template(&self) -> &str {
        &self.template
    }

    pub fn get_result_id(&self) -> &str {
        &self.result_id
    }
}
