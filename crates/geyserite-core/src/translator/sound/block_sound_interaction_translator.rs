//! Block sound interaction dispatch
//!
//! Ported from:
//! - org/geysermc/geyser/translator/sound/BlockSoundInteractionTranslator.java
//! - org/geysermc/geyser/translator/sound/SoundTranslator.java (the `@SoundTranslator`
//!   annotation, ported here as [`SoundTranslatorConstraints`] - see `translator/sound/mod.rs`)
//! - org/geysermc/geyser/registry/loader/SoundTranslatorRegistryLoader.java (annotation-scanning
//!   registration - ported here as the manual [`registrations`] list, since Rust has no runtime
//!   reflection to scan for `@SoundTranslator`-annotated classes)
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/sound/BlockSoundInteractionTranslator.java
//!
//! Dispatches to the [`SoundInteractionTranslator`] implementation registered for a right-clicked
//! block, matching the block/item/sneaking constraints from each implementor's Java
//! `@SoundTranslator` annotation.

use once_cell::sync::Lazy;

use crate::inventory::GeyserItemStack;
use crate::session::GeyserSession;

use super::block::{
    BucketSoundInteractionTranslator, ButtonSoundInteractionTranslator,
    ComparatorSoundInteractionTranslator, FlintAndSteelInteractionTranslator,
    GrassPathInteractionTranslator, HoeInteractionTranslator, LeverSoundInteractionTranslator,
    OpenableSoundInteractionTranslator,
};
use super::SoundInteractionTranslator;

/// The value type [`BlockSoundInteractionTranslator`] implementors receive - the Java block state
/// that was right-clicked.
///
/// Java's `BlockState` carries the block's Java identifier plus its full decoded set of state
/// properties (`state.toString()` -> `"minecraft:oak_door[facing=north,...]"`,
/// `state.getValue(Properties.OPEN)`, etc.). There's no generic per-property Java block state
/// decoder in this port (see [`crate::registry::BlockRegistries::lectern_has_book`]'s doc comment
/// for the same gap elsewhere), so per-property reads here go through the dedicated derived
/// registries ([`crate::registry::BlockRegistries::open`],
/// [`crate::registry::BlockRegistries::powered`],
/// [`crate::registry::BlockRegistries::comparator_compare_mode`]) instead of a generic property
/// map. `identifier` is the block's *base* Java identifier (no state properties, e.g.
/// `"minecraft:oak_door"`) - Java's `state.toString().contains(...)` block-name checks (both the
/// `@SoundTranslator(blocks = ...)` constraint below and ad hoc checks like
/// `OpenableSoundInteractionTranslator`'s `identifier.contains("iron")`) only ever match against
/// the block name portion anyway, never a property value, so the base identifier is sufficient
/// for those.
#[derive(Debug, Clone)]
pub struct InteractionBlockState {
    /// The Java block state ID that was right-clicked.
    pub java_block_state: i32,
    /// The block's base Java identifier (e.g. `"minecraft:oak_door"`), from
    /// [`crate::registry::BlockRegistries::java_blocks`].
    pub identifier: String,
}

/// Marker trait for [`SoundInteractionTranslator`] implementations that handle block right-clicks.
///
/// Ported from `BlockSoundInteractionTranslator.java`, which is `interface
/// BlockSoundInteractionTranslator extends SoundInteractionTranslator<BlockState>` in Java - a
/// blanket impl here reproduces that "any translator of the right value type automatically
/// qualifies" relationship without needing every implementor to name this trait explicitly.
pub trait BlockSoundInteractionTranslator:
    SoundInteractionTranslator<InteractionBlockState> + Send + Sync
{
}

impl<T> BlockSoundInteractionTranslator for T where
    T: SoundInteractionTranslator<InteractionBlockState> + Send + Sync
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
    static REGISTRATIONS: Lazy<Vec<Registration>> = Lazy::new(|| {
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
pub fn handle_block_interaction(session: &GeyserSession, position: (f32, f32, f32), state: &InteractionBlockState) {
    // If we need to get the hand identifier, only get it once and save it to a variable
    let mut hand_identifier: Option<String> = None;

    for registration in registrations() {
        if !registration.constraints.blocks.is_empty() {
            let contains = registration
                .constraints
                .blocks
                .iter()
                .any(|b| state.identifier.contains(b));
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

        registration.translator.translate(session, position, state.clone());
    }
}

/// Resolves the Java identifier (e.g. `"minecraft:flint_and_steel"`) of an item stack.
///
/// Matches Java's `itemInHand.asItem().javaIdentifier()`.
pub(crate) fn item_java_identifier(session: &GeyserSession, item: &GeyserItemStack) -> String {
    session
        .item_mappings()
        .get_mapping(item.java_id())
        .map(|mapping| mapping.java_identifier.clone())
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

    let can_place_on = item_in_hand
        .components()
        .and_then(|components| components.can_place_on.as_ref());
    match can_place_on {
        None => true,
        Some(predicates) if predicates.is_empty() => true,
        // Component exists with predicates - Java's loop body is a no-op (unimplemented), so this
        // always returns false here, matching that.
        Some(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interaction_block_state_carries_identifier() {
        let state = InteractionBlockState {
            java_block_state: 42,
            identifier: "minecraft:oak_door".to_string(),
        };
        assert_eq!(state.java_block_state, 42);
        assert_eq!(state.identifier, "minecraft:oak_door");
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
