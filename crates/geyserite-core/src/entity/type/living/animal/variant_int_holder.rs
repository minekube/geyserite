//! Extension to VariantHolder to make it easier to implement on mobs that use bedrock's metadata system
//!
//! Ported from: org/geysermc/geyser/entity/type/living/animal/VariantIntHolder.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal/VariantIntHolder.java

use super::variant_holder::{BuiltIn as VariantBuiltIn, VariantHolder};

/// Extension to `VariantHolder` to make it easier to implement on mobs that use bedrock's metadata system to set their variants, which are quite common.
pub trait VariantIntHolder: VariantHolder<Self::BuiltIn> {
    type BuiltIn: BuiltIn;

    fn set_bedrock_variant(&mut self, variant: Self::BuiltIn) {
        self.set_bedrock_variant_id(variant.ordinal());
    }

    /// Should set the variant on bedrock's metadata. The bedrock ID has already been checked and is always valid.
    fn set_bedrock_variant_id(&mut self, bedrock_id: usize);
}

/// The enum constants should be ordered in the order of their bedrock network ID.
pub trait BuiltIn: VariantBuiltIn {
    /// Returns the ordinal position of this variant (0-indexed).
    fn ordinal(&self) -> usize;
}
