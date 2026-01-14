//! Player head item with profile resolution and custom naming
//!
//! Ported from: org/geysermc/geyser/item/type/PlayerHeadItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/PlayerHeadItem.java

use crate::item::r#type::BlockItem;
use crate::item::{Rarity, TooltipOptions};
use crate::level::block::r#type::Block;
use crate::session::GeyserSession;
use crate::skin::SkinManager;
use crate::text::{ChatColor, MinecraftLocale};
use crate::translator::item::BedrockItemBuilder;
use geyserite_protocol_java::protocol::data::game::item::component::{DataComponents, DataComponentTypes};

/// Player head item with skin profile resolution
pub struct PlayerHeadItem {
    base: BlockItem,
}

impl PlayerHeadItem {
    /// Creates a new player head item
    pub fn new(builder: BlockItem::Builder, block: Block, other_blocks: Vec<Block>) -> Self {
        Self {
            base: BlockItem::new(builder, block, other_blocks),
        }
    }

    /// Translates components to Bedrock format with resolved profile name
    pub fn translate_components_to_bedrock(
        &self,
        session: &GeyserSession,
        components: &DataComponents,
        tooltip: &TooltipOptions,
        builder: &mut BedrockItemBuilder,
    ) {
        self.base.translate_components_to_bedrock(session, components, tooltip, builder);

        // Use the correct color, determined by the rarity of the item
        let rarity_id = components
            .get(DataComponentTypes::Rarity)
            .copied()
            .unwrap_or(Rarity::Common as i32);
        let rarity = Rarity::from_id(rarity_id).color();

        if let Some(profile) = components.get(DataComponentTypes::Profile) {
            // Ideally we'd update the item once the profile is resolved,
            // but there's no good way of doing this as we don't know where the item is in an inventory after we have translated it
            // So, we request a resolve here, and if the profile has already been resolved it will be returned instantly from cache.
            // If not, the next time the item will be translated the profile will probably have been resolved
            if let Some(resolved) = SkinManager::resolve_profile(profile).now_or_never().flatten() {
                if let Some(name) = resolved.name() {
                    // Add correct name of player skull
                    let display_name = format!(
                        "{}{}{}",
                        ChatColor::Reset,
                        ChatColor::Escape,
                        rarity,
                        MinecraftLocale::get_locale_string("block.minecraft.player_head.named", session.locale())
                            .replace("%s", name)
                    );
                    builder.set_custom_name(&display_name);
                } else {
                    // No name found so default to "Player Head"
                    let display_name = format!(
                        "{}{}{}",
                        ChatColor::Reset,
                        ChatColor::Escape,
                        rarity,
                        MinecraftLocale::get_locale_string("block.minecraft.player_head", session.locale())
                    );
                    builder.set_custom_name(&display_name);
                }
            }
        }
    }
}
