//! Firework rocket item with explosion effects
//!
//! Ported from: org/geysermc/geyser/item/type/FireworkRocketItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/FireworkRocketItem.java
//!
//! ## Known gap vs. upstream commit bf93cc308a8b3da35c26d895839723e94bed72da
//!
//! ("Change cakes, armor stand stack size to match JE, make fireworks rocket boosting server
//! controlled. (#5673)"): that commit makes `minecraft:firework_rocket` a Bedrock data-driven
//! item (via `ItemRegistryPopulator.fromItemDefinitionToDataDriven`, giving it `max_stack_size:
//! 64` explicitly and an `item.fireworks.name` display name) so Geyser can control firework
//! elytra boosting server-side instead of relying on Bedrock's built-in client-predicted boost
//! for the vanilla item. Because the item becomes data-driven, Bedrock no longer renders the
//! `Fireworks`/`Explosions` NBT natively, so the commit also adds lore-line generation
//! (`item.fireworks.flight`, `item.fireworksCharge.*` translation strings, driven by
//! `FireworkColor`'s new `name` field for color-name lookups) so the flight duration/explosion
//! details remain visible as tooltip text.
//!
//! None of that is ported here: `registry/populator/item.rs` has no mechanism yet to register a
//! Bedrock item as data-driven with custom `item_properties`/`minecraft:icon`/
//! `minecraft:display_name` NBT components (the infrastructure Java's
//! `fromItemDefinitionToDataDriven` provides), and there is no server-side elytra-boost
//! simulation to replace Bedrock's client-predicted one. Only the independent
//! `translate_nbt_to_java` flight-duration/empty-explosions bug fix from that same commit is
//! ported below - it's correct and useful regardless of whether the item is made data-driven.
//!
//! Follow-up commit bfbdedd23b3c12afde1bdfaedc531499d30f2d5f ("Fix: play swing animation when
//! using fireworks (#6234)") adds a `swing: bool` parameter to that same
//! `fromItemDefinitionToDataDriven` helper, which for `firework_rocket` (and only that item)
//! adds `minecraft:throwable` (`do_swing_animation: true`) and `minecraft:projectile`
//! (`projectile_entity: "minecraft:snowball"`) components - without them, since the item is data
//! driven, Bedrock no longer plays the arm-swing animation when using a firework rocket. Also
//! unported for the same reason; fold this in alongside the data-driven registration work above.

use crate::item::r#type::{BedrockRequiresTagItem, Item};
use crate::item::TooltipOptions;
use crate::level::FireworkColor;
use crate::registry::r#type::ItemMapping;
use crate::session::GeyserSession;
use crate::translator::item::BedrockItemBuilder;
use geyserite_protocol_java::data::game::item::component::{
    DataComponents, DataComponentTypes, Fireworks
};

/// Firework rocket with flight duration and explosions
pub struct FireworkRocketItem {
    base: Item,
}

impl FireworkRocketItem {
    /// Creates a new firework rocket item
    pub fn new(java_identifier: String, builder: Item::Builder) -> Self {
        Self {
            base: Item::new(java_identifier, builder),
        }
    }

    /// Translates components to Bedrock format with fireworks data
    pub fn translate_components_to_bedrock(
        &self,
        session: &GeyserSession,
        components: &DataComponents,
        tooltip: &TooltipOptions,
        builder: &mut BedrockItemBuilder,
    ) {
        self.base.translate_components_to_bedrock(session, components, tooltip, builder);

        let Some(fireworks) = components.get(DataComponentTypes::Fireworks) else {
            return;
        };

        let mut fireworks_nbt = bedrockrs_nbt::NbtMap::builder();
        fireworks_nbt.insert(
            "Flight".to_string(),
            bedrockrs_nbt::NbtValue::Byte(fireworks.flight_duration() as i8),
        );

        let explosions = fireworks.explosions();
        if !explosions.is_empty() {
            let mut explosion_nbt = Vec::new();
            for explosion in explosions {
                explosion_nbt.push(bedrockrs_nbt::NbtValue::Compound(
                    Self::translate_explosion_to_bedrock(explosion),
                ));
            }
            fireworks_nbt.insert(
                "Explosions".to_string(),
                bedrockrs_nbt::NbtValue::List(bedrockrs_nbt::NbtType::Compound, explosion_nbt),
            );
        } else {
            // This is the default firework
            fireworks_nbt.insert(
                "Explosions".to_string(),
                bedrockrs_nbt::NbtValue::List(bedrockrs_nbt::NbtType::Compound, Vec::new()),
            );
        }

        builder.put_compound("Fireworks", fireworks_nbt.build());
    }

    /// Translates NBT from Bedrock to Java components
    pub fn translate_nbt_to_java(
        &self,
        session: &GeyserSession,
        bedrock_tag: &bedrockrs_nbt::NbtMap,
        components: &mut DataComponents,
        mapping: &ItemMapping,
    ) {
        self.base.translate_nbt_to_java(session, bedrock_tag, components, mapping);

        if let Some(fireworks_tag) = bedrock_tag.get_compound("Fireworks") {
            if !fireworks_tag.is_empty() {
                // Ported from: upstream commit bf93cc308a8b3da35c26d895839723e94bed72da
                // ("Change cakes, armor stand stack size to match JE, make fireworks rocket
                // boosting server controlled. (#5673)"). Previously flight duration was
                // hardcoded to 1 instead of reading the actual "Flight" NBT byte that
                // `translate_components_to_bedrock` writes, and the `Fireworks` component was
                // dropped entirely (not just left with an empty explosion list) whenever
                // `Explosions` was empty.
                let flight_duration = fireworks_tag.get_byte("Flight").unwrap_or(1);

                if let Some(explosions) = fireworks_tag.get_list("Explosions", bedrockrs_nbt::NbtType::Compound) {
                    if !explosions.is_empty() {
                        let mut java_explosions = Vec::new();
                        for explosion in explosions {
                            if let Some(java_explosion) = Self::translate_explosion_to_java(explosion) {
                                java_explosions.push(java_explosion);
                            }
                        }
                        components.put(
                            DataComponentTypes::Fireworks,
                            Fireworks::new(flight_duration as i32, java_explosions),
                        );
                    } else {
                        components.put(
                            DataComponentTypes::Fireworks,
                            Fireworks::new(flight_duration as i32, Vec::new()),
                        );
                    }
                }
            }
        }
    }

    /// Translates explosion from Java to Bedrock format
    pub fn translate_explosion_to_bedrock(explosion: &Fireworks::FireworkExplosion) -> bedrockrs_nbt::NbtMap {
        let mut new_explosion_data = bedrockrs_nbt::NbtMap::builder();

        new_explosion_data.insert(
            "FireworkType".to_string(),
            bedrockrs_nbt::NbtValue::Byte(explosion.shape_id() as i8),
        );

        let old_colors = explosion.colors();
        let mut colors = Vec::with_capacity(old_colors.len());
        for &color in old_colors {
            colors.push(FireworkColor::from_java_rgb(color) as i8);
        }
        new_explosion_data.insert(
            "FireworkColor".to_string(),
            bedrockrs_nbt::NbtValue::ByteArray(colors),
        );

        let fade_colors = explosion.fade_colors();
        let mut fade_bytes = Vec::with_capacity(fade_colors.len());
        for &color in fade_colors {
            fade_bytes.push(FireworkColor::from_java_rgb(color) as i8);
        }
        new_explosion_data.insert(
            "FireworkFade".to_string(),
            bedrockrs_nbt::NbtValue::ByteArray(fade_bytes),
        );

        new_explosion_data.insert(
            "FireworkTrail".to_string(),
            bedrockrs_nbt::NbtValue::Byte(if explosion.has_trail() { 1 } else { 0 }),
        );
        new_explosion_data.insert(
            "FireworkFlicker".to_string(),
            bedrockrs_nbt::NbtValue::Byte(if explosion.has_twinkle() { 1 } else { 0 }),
        );

        new_explosion_data.build()
    }

    /// Translates explosion from Bedrock to Java format
    ///
    /// The only thing that the Bedrock creative inventory has - as of 1.20.80 - is color.
    pub fn translate_explosion_to_java(explosion: &bedrockrs_nbt::NbtMap) -> Option<Fireworks::FireworkExplosion> {
        if let Some(java_colors) = explosion.get_byte_array("FireworkColor") {
            let mut colors = Vec::with_capacity(java_colors.len());
            for &color in java_colors {
                colors.push(FireworkColor::from_bedrock_id(color as u8));
            }

            Some(Fireworks::FireworkExplosion::new(
                0,
                colors,
                Vec::new(), // EMPTY_ARRAY
                false,
                false,
            ))
        } else {
            None
        }
    }
}

impl BedrockRequiresTagItem for FireworkRocketItem {}
