//! Interface to help set up data-driven entity variants for mobs
//!
//! Ported from: org/geysermc/geyser/entity/type/living/animal/VariantHolder.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal/VariantHolder.java

use crate::session::cache::registry::JavaRegistryKey;
use crate::session::cache::RegistryCache;
use crate::session::GeyserSession;
use geyserite_protocol_java::metadata::IntEntityMetadata;
use std::fmt::Debug;

/// Interface to help set up data-driven entity variants for mobs.
///
/// Data-driven variants are sent as an int ID of their variant registry by Java, but can be a metadata ID or entity property on bedrock.
/// This interface helps translate data-driven variants to built-in bedrock ones.
///
/// Implementations usually have to implement `variant_registry()` and `set_bedrock_variant()`, and should also
/// have an enum with built-in variants on bedrock (implementing `BuiltIn`).
pub trait VariantHolder<BedrockVariant: BuiltIn> {
    fn set_variant(&mut self, variant: &IntEntityMetadata) {
        self.set_variant_from_java_id(variant.primitive_value());
    }

    /// Sets the variant of the entity.
    fn set_variant_from_java_id(&mut self, variant: i32) {
        let session = self.get_session();
        let bedrock_variant = self.variant_registry().value(session, variant);
        self.set_bedrock_variant(bedrock_variant);
    }

    fn get_session(&self) -> &GeyserSession;

    /// The registry in `JavaRegistries` for this mob's variants. The registry can utilise the `reader()` method
    /// to create a reader to be used in `RegistryCache`.
    fn variant_registry(&self) -> &JavaRegistryKey<BedrockVariant>;

    /// Should set the variant for bedrock.
    fn set_bedrock_variant(&mut self, bedrock_variant: BedrockVariant);

    /// Creates a registry reader for this mob's variants.
    ///
    /// This reader simply matches the identifiers of registry entries with built-in variants. If no built-in variant matches, the fallback/default is returned.
    fn reader<V: BuiltIn + Clone + Debug + 'static>(
        variants: &'static [V],
        fallback: V,
    ) -> impl Fn(&RegistryCache::Context) -> V {
        move |context: &RegistryCache::Context| {
            for variant in variants {
                if variant.java_identifier() == context.id() {
                    return variant.clone();
                }
            }
            fallback.clone()
        }
    }
}

/// Should be implemented on an enum within the entity class. The enum lists vanilla variants that can appear on bedrock.
///
/// The enum constants should be named the same as their Java identifiers.
pub trait BuiltIn: Clone + Debug {
    fn name(&self) -> &'static str;

    fn java_identifier(&self) -> String {
        format!("minecraft:{}", self.name().to_lowercase())
    }
}
