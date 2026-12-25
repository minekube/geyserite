//! The tags that vanilla has, and sets of registry entries that may be a tag

/// Defines a constant for each tag of a registry
macro_rules! tags {
    ($tags:ident: $type:ty, $registry:ident; $($name:ident = $key:literal,)*) => {
        pub struct $tags;

        impl $tags {
            #[cfg(test)]
            pub const ALL: &'static [super::Tag<$type>] = &[$(Self::$name),*];

            $(pub const $name: super::Tag<$type> =
                super::Tag::new(JavaRegistries::$registry, concat!("minecraft:", $key));)*
        }
    };
}

mod banner_pattern_tag;
mod block_tag;
mod dialog_tag;
mod enchantment_tag;
mod geyser_holder_set;
mod item_tag;
mod tag;

pub use banner_pattern_tag::BannerPatternTag;
pub use block_tag::BlockTag;
pub use dialog_tag::DialogTag;
pub use enchantment_tag::EnchantmentTag;
pub use geyser_holder_set::GeyserHolderSet;
pub use item_tag::ItemTag;
pub use tag::Tag;
