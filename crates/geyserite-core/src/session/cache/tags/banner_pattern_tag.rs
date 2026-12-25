//! The banner pattern tags of vanilla
//!
//! Ported from: org/geysermc/geyser/session/cache/tags/BannerPatternTag.java

use crate::inventory::banner::BannerPattern;
use crate::registry::java::JavaRegistries;

tags! {
    BannerPatternTag: BannerPattern, BANNER_PATTERN;
    NO_ITEM_REQUIRED = "no_item_required",
}
