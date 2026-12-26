//! Block sound interaction dispatch
//!
//! Ported from:
//! - org/geysermc/geyser/translator/sound/BlockSoundInteractionTranslator.java
//! - org/geysermc/geyser/translator/sound/SoundTranslator.java (the `@SoundTranslator`
//!   annotation, ported here as [`SoundTranslatorConstraints`] - see `translator/sound/mod.rs`)
//! - org/geysermc/geyser/registry/loader/SoundTranslatorRegistryLoader.java (annotation-scanning
//!   registration - ported here as the manual [`registrations`] list, since Rust has no runtime
//!   reflection to scan for `@SoundTranslator`-annotated classes)
//!
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/sound/BlockSoundInteractionTranslator.java
//!
//! Dispatches to the [`SoundInteractionTranslator`] implementation registered for a right-clicked
//! block, matching the block/item/sneaking constraints from each implementor's Java
//! `@SoundTranslator` annotation.

use geyserite_protocol_java::data::{DataComponentType, DataComponentValue};
use std::sync::LazyLock;

use crate::inventory::GeyserItemStack;
use crate::level::block::BlockState;
use crate::session::GeyserSession;

use super::block::{
    BucketSoundInteractionTranslator, ButtonSoundInteractionTranslator,
    ComparatorSoundInteractionTranslator, FlintAndSteelInteractionTranslator,
    GrassPathInteractionTranslator, HoeInteractionTranslator, LeverSoundInteractionTranslator,
    OpenableSoundInteractionTranslator,
};
use super::SoundInteractionTranslator;

/// Marker trait for [`SoundInteractionTranslator`] implementations that handle block right-clicks.
///
/// Ported from `BlockSoundInteractionTranslator.java`, which is `interface
/// BlockSoundInteractionTranslator extends SoundInteractionTranslator<BlockState>` in Java - a
/// blanket impl here reproduces that "any translator of the right value type automatically
/// qualifies" relationship without needing every implementor to name this trait explicitly.
pub trait BlockSoundInteractionTranslator:
    SoundInteractionTranslator<BlockState> + Send + Sync
{
}

impl<T> BlockSoundInteractionTranslator for T where
    T: SoundInteractionTranslator<BlockState> + Send + Sync
{
}

/// Ported from the `@SoundTranslator` annotation (`SoundTranslator.java`) - see
/// `translator/sound/mod.rs`'s module doc for why Rust doesn't need reflection/annotations here:
/// each implementor's constraints are declared directly alongside its registration in
/// [`registrations`] instead.
pub struct SoundTranslatorConstraints {
    /// The identifier(s) that the placed block must contain one of. Empty = ignore (matches any
    /// block). Matches Java's `@SoundTranslator#blocks`.
    pub blocks: &'static [&'static str],
    /// The identifier(s) that the player's hand item must contain one of. Empty = ignore.
    /// Matches Java's `@SoundTranslator#items`.
    pub items: &'static [&'static str],
    /// Whether the interaction should still fire even when the player is sneaking while holding
    /// something. Matches Java's `@SoundTranslator#ignoreSneakingWhileHolding`.
    pub ignore_sneaking_while_holding: bool,
}

struct Registration {
    constraints: SoundTranslatorConstraints,
    translator: Box<dyn BlockSoundInteractionTranslator>,
}

/// Ported from `Registries.SOUND_TRANSLATORS` (populated via `SoundTranslatorRegistryLoader`
/// class-path scanning in Java) - the fixed set of `@SoundTranslator`-annotated classes,
/// registered directly since Rust has no equivalent reflection scan. One entry per concrete
/// translator in `translator/sound/block/`.
fn registrations() -> &'static Vec<Registration> {
    static REGISTRATIONS: LazyLock<Vec<Registration>> = LazyLock::new(|| {
        vec![
            // @SoundTranslator(items = "flint_and_steel", ignoreSneakingWhileHolding = true)
            Registration {
                constraints: SoundTranslatorConstraints {
                    blocks: &[],
                    items: &["flint_and_steel"],
                    ignore_sneaking_while_holding: true,
                },
                translator: Box::new(FlintAndSteelInteractionTranslator),
            },
            // @SoundTranslator(blocks = "grass_path", items = "shovel", ignoreSneakingWhileHolding = true)
            Registration {
                constraints: SoundTranslatorConstraints {
                    blocks: &["grass_path"],
                    items: &["shovel"],
                    ignore_sneaking_while_holding: true,
                },
                translator: Box::new(GrassPathInteractionTranslator),
            },
            // @SoundTranslator(blocks = "button")
            Registration {
                constraints: SoundTranslatorConstraints {
                    blocks: &["button"],
                    items: &[],
                    ignore_sneaking_while_holding: false,
                },
                translator: Box::new(ButtonSoundInteractionTranslator),
            },
            // @SoundTranslator(blocks = "farmland", items = "hoe", ignoreSneakingWhileHolding = true)
            Registration {
                constraints: SoundTranslatorConstraints {
                    blocks: &["farmland"],
                    items: &["hoe"],
                    ignore_sneaking_while_holding: true,
                },
                translator: Box::new(HoeInteractionTranslator),
            },
            // @SoundTranslator(blocks = "comparator")
            Registration {
                constraints: SoundTranslatorConstraints {
                    blocks: &["comparator"],
                    items: &[],
                    ignore_sneaking_while_holding: false,
                },
                translator: Box::new(ComparatorSoundInteractionTranslator),
            },
            // @SoundTranslator(blocks = "lever")
            Registration {
                constraints: SoundTranslatorConstraints {
                    blocks: &["lever"],
                    items: &[],
                    ignore_sneaking_while_holding: false,
                },
                translator: Box::new(LeverSoundInteractionTranslator),
            },
            // @SoundTranslator(blocks = {"door", "fence_gate"})
            Registration {
                constraints: SoundTranslatorConstraints {
                    blocks: &["door", "fence_gate"],
                    items: &[],
                    ignore_sneaking_while_holding: false,
                },
                translator: Box::new(OpenableSoundInteractionTranslator),
            },
            // @SoundTranslator(items = "bucket", ignoreSneakingWhileHolding = true)
            Registration {
                constraints: SoundTranslatorConstraints {
                    blocks: &[],
                    items: &["bucket"],
                    ignore_sneaking_while_holding: true,
                },
                translator: Box::new(BucketSoundInteractionTranslator),
            },
        ]
    });
    &REGISTRATIONS
}

/// Handles the block interaction when a player right-clicks a block.
///
/// Ported from `BlockSoundInteractionTranslator#handleBlockInteraction` (static method in Java).
pub fn handle_block_interaction(session: &GeyserSession, position: (f32, f32, f32), state: BlockState) {
    // If we need to get the hand identifier, only get it once and save it to a variable
    let mut hand_identifier: Option<String> = None;
    let block = state.identifier().unwrap_or_default();

    for registration in registrations() {
        if !registration.constraints.blocks.is_empty() {
            let contains = registration
                .constraints
                .blocks
                .iter()
                .any(|b| block.contains(b));
            if !contains {
                continue;
            }
        }

        let item_in_hand = session.player_inventory().read().item_in_hand().clone();
        if !registration.constraints.items.is_empty() {
            if item_in_hand.is_empty() {
                continue;
            }
            let identifier = hand_identifier
                .get_or_insert_with(|| item_java_identifier(session, &item_in_hand));
            let contains = registration
                .constraints
                .items
                .iter()
                .any(|i| identifier.contains(i));
            if !contains {
                continue;
            }
        }

        if session.sneaking() && !registration.constraints.ignore_sneaking_while_holding && !item_in_hand.is_empty() {
            continue;
        }

        registration.translator.translate(session, position, state);
    }
}

/// Resolves the Java identifier (e.g. `"minecraft:flint_and_steel"`) of an item stack.
///
/// Matches Java's `itemInHand.asItem().javaIdentifier()`.
pub(crate) fn item_java_identifier(session: &GeyserSession, item: &GeyserItemStack) -> String {
    session
        .item_mappings()
        .get_mapping(item.java_id())
        .map(|mapping| mapping.java_identifier.to_string())
        .unwrap_or_default()
}

/// Determines if the adventure gamemode would prevent this item from actually succeeding.
///
/// Ported from `BlockSoundInteractionTranslator#canInteract`. Only
/// [`crate::translator::sound::block::BucketSoundInteractionTranslator`] calls this in Java.
///
/// Java's own implementation has an empty predicate loop (it iterates the `CAN_PLACE_ON`
/// predicates but never actually tests the block against any of them - an acknowledged gap left
/// unfinished upstream), so any adventure-mode item with a non-empty `CAN_PLACE_ON` component
/// unconditionally returns `false` here regardless of what the predicates actually say - this
/// matches that incompleteness exactly rather than inventing a real predicate check Java itself
/// doesn't have.
pub fn can_interact(session: &GeyserSession, item_in_hand: &GeyserItemStack) -> bool {
    // Matches Java's `session.getGameMode() != GameMode.ADVENTURE` check - see
    // `crate::translator::inventory::player`'s private `game_mode` module for the same constant.
    const ADVENTURE: u32 = 2;
    if session.game_mode() != ADVENTURE {
        // There are no restrictions on the item
        return true;
    }

    match item_in_hand.component(DataComponentType::CanPlaceOn).as_deref() {
        // Component exists with predicates - Java's loop body is a no-op (unimplemented), so this
        // always returns false here, matching that.
        Some(DataComponentValue::AdventureModePredicate(it)) => it.predicates.is_empty(),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::{level_events, sound_events, LevelEventPacket, LevelSoundEventPacket};

    use super::*;
    use crate::level::block::java_block::state;

    #[tokio::test]
    async fn blocks_sound_like_what_they_do() {
        let session = GeyserSession::for_test().await;
        let sound = |block, properties: &[_]| {
            handle_block_interaction(&session, (1.0, 2.0, 3.0), state(block, properties));
            let sounds = session.take_sent::<LevelSoundEventPacket>();
            sounds.first().map(|sound| sound.sound)
        };
        // Oak is the one that Bedrock has no name for in the identifier
        for (block, opened, closed) in [
            ("oak_door", sound_events::DOOR_OPEN, sound_events::DOOR_CLOSE),
            ("oak_trapdoor", sound_events::TRAPDOOR_OPEN, sound_events::TRAPDOOR_CLOSE),
            ("cherry_trapdoor", sound_events::TRAPDOOR_OPEN, sound_events::TRAPDOOR_CLOSE),
            ("oak_fence_gate", sound_events::FENCE_GATE_OPEN, sound_events::FENCE_GATE_CLOSE),
        ] {
            assert_eq!(sound(block, &[("open", "true"), ("powered", "false")]), Some(opened), "{block}");
            assert_eq!(sound(block, &[("open", "false"), ("powered", "true")]), Some(closed), "{block}");
        }
        assert_eq!(sound("iron_door", &[("open", "true")]), None);
        assert_eq!(sound("stone_button", &[("powered", "true")]), Some(sound_events::BUTTON_CLICK_ON));
        assert_eq!(sound("stone_button", &[("powered", "false")]), Some(sound_events::BUTTON_CLICK_OFF));

        let click = |block, properties: &[_]| {
            handle_block_interaction(&session, (1.0, 2.0, 3.0), state(block, properties));
            let event = session.take_sent::<LevelEventPacket>().remove(0);
            assert_eq!(event.event_type, level_events::SOUND_CLICK);
            event.data
        };
        assert_eq!(click("lever", &[("powered", "true")]), 600);
        assert_eq!(click("lever", &[("powered", "false")]), 500);
        assert_eq!(click("comparator", &[("mode", "compare"), ("powered", "true")]), 500);
        assert_eq!(click("comparator", &[("mode", "subtract"), ("powered", "false")]), 550);
    }

    #[test]
    fn registrations_cover_all_eight_java_translators() {
        // One registration per file in `translator/sound/block/`, matching the eight
        // `@SoundTranslator`-annotated classes in
        // `upstream/GeyserMC/Geyser/core/src/main/java/org/geysermc/geyser/translator/sound/block/`.
        assert_eq!(registrations().len(), 8);
    }

    #[test]
    fn flint_and_steel_constraint_matches_java_annotation() {
        let reg = &registrations()[0];
        assert!(reg.constraints.blocks.is_empty());
        assert_eq!(reg.constraints.items, &["flint_and_steel"]);
        assert!(reg.constraints.ignore_sneaking_while_holding);
    }

    #[test]
    fn openable_constraint_matches_door_and_fence_gate() {
        let reg = registrations()
            .iter()
            .find(|r| r.constraints.blocks == ["door", "fence_gate"])
            .expect("OpenableSoundInteractionTranslator registration");
        assert!(reg.constraints.items.is_empty());
        assert!(!reg.constraints.ignore_sneaking_while_holding);
    }
}
