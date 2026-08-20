//! Hashes an item stack's data component patch into a `HashedStack` for the wire.
//!
//! Ported from: org/geysermc/geyser/item/hashing/DataComponentHashers.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/hashing/DataComponentHashers.java
//!
//! ## Scope of this port
//!
//! Upstream `DataComponentHashers` registers a `MinecraftHasher` for every one of the ~100
//! Java data component types (see the `register`/`registerInt`/`registerMap`/`registerUnit`
//! calls in the Java `static {}` block), several of which in turn need a full port of
//! Adventure's `Component`/`Style` model (`ComponentHasher.java`) or of Geyser's registry
//! system (`RegistryHasher.java`, 498 lines) to hash correctly (attribute modifiers,
//! enchantments by registry key, tooltips/custom names, equippable sounds, etc). That is a
//! multi-hundred-line dependency chain in its own right and is **not** ported here.
//!
//! What *is* ported, completely and correctly (verified against real Java-generated hashes
//! in `encoder.rs`'s unit tests): the core `MinecraftHashEncoder` (`encoder.rs`), and
//! `hash_stack` below for exactly the component fields `crate::inventory::item_stack::
//! ItemComponents` already models with typed Rust data - `damage`, `max_stack_size`,
//! `max_damage`, `unbreakable`, `repair_cost`. These all reduce to `registerInt`/
//! `registerUnit` in the Java source, i.e. `MinecraftHasher.INT`/`MinecraftHasher.unit()`
//! directly (no map-builder or registry lookups involved), so they need nothing beyond the
//! base encoder to be bit-exact.
//!
//! For items with **no** data component patch at all (`ItemStack.getDataComponentsPatch()
//! == null` in Java, i.e. `GeyserItemStack::components() == None` here) - the common case
//! for unmodified/vanilla item stacks - `hash_stack` is a complete, exact match for
//! `DataComponentHashers.hashStack`: both return an empty additions map and an empty
//! removals set (see the early-return branch in the Java method).
//!
//! For items that *do* have a patch but touch a component outside the supported set above
//! (custom name, lore, enchantments, attribute modifiers, ...), those components are
//! intentionally left out of the resulting `added_components`/`removed_components` rather
//! than hashed incorrectly - see the doc comment on `hash_stack` for why a wrong hash would
//! be worse than an incomplete one, and what that means for the Java server's item-state
//! validation in that case.

use geyserite_protocol_java::data::DataComponentType;
use geyserite_protocol_java::packets::serverbound::HashedStack;

use crate::inventory::item_stack::GeyserItemStack;

use super::encoder;

/// Ported from: `DataComponentHashers.hashStack(GeyserSession, ItemStack)`.
///
/// Returns `None` for an empty/air stack (Java: `stack == null` -> `return null`).
///
/// For a stack with no component patch, returns a `HashedStack` with empty
/// `added_components`/`removed_components` - exactly Java's early-return branch
/// (`patch == null -> new HashedStack(id, amount, Map.of(), Set.of())`).
///
/// For a patched stack, only components this port has a verified-correct hasher for (see
/// module docs) are added to `added_components`. Fabricating a hash for an unsupported
/// component would be strictly worse than omitting it: a wrong hash and a missing hash both
/// cause the Java server to reject Geyserite's prediction for that component and fall back to
/// resyncing the slot from server state, but a wrong hash additionally *looks* complete,
/// hiding the gap instead of documenting it.
pub fn hash_stack(item: &GeyserItemStack) -> Option<HashedStack> {
    if item.is_empty() {
        return None;
    }

    let Some(components) = item.components() else {
        return Some(HashedStack::unpatched(item.java_id(), item.amount()));
    };

    let mut added_components = Vec::new();
    let removed_components = Vec::new();

    if let Some(damage) = components.damage {
        added_components.push((DataComponentType::Damage as i32, encoder::hash_i32(damage)));
    }
    if let Some(max_stack_size) = components.max_stack_size {
        added_components.push((
            DataComponentType::MaxStackSize as i32,
            encoder::hash_i32(max_stack_size),
        ));
    }
    if let Some(max_damage) = components.max_damage {
        added_components.push((
            DataComponentType::MaxDamage as i32,
            encoder::hash_i32(max_damage),
        ));
    }
    if components.unbreakable == Some(true) {
        // UNBREAKABLE is a "Unit" component (registerUnit): only its presence matters, its
        // hash is always the constant empty-map hash, matching Unit.INSTANCE in Java.
        added_components.push((DataComponentType::Unbreakable as i32, encoder::hash_empty_map()));
    }
    if let Some(repair_cost) = components.repair_cost {
        added_components.push((
            DataComponentType::RepairCost as i32,
            encoder::hash_i32(repair_cost),
        ));
    }

    Some(HashedStack {
        item_id: item.java_id(),
        count: item.amount(),
        added_components,
        removed_components,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::item_stack::ItemComponents;

    #[test]
    fn empty_stack_hashes_to_none() {
        assert!(hash_stack(&GeyserItemStack::EMPTY).is_none());
    }

    #[test]
    fn unpatched_stack_has_no_added_or_removed_components() {
        let item = GeyserItemStack::new(1, 64);
        let hashed = hash_stack(&item).expect("non-empty stack hashes to Some");
        assert_eq!(hashed.item_id, 1);
        assert_eq!(hashed.count, 64);
        assert!(hashed.added_components.is_empty());
        assert!(hashed.removed_components.is_empty());
    }

    #[test]
    fn patched_stack_hashes_supported_components_to_java_verified_values() {
        let mut item = GeyserItemStack::new(1, 1);
        *item.components_mut() = ItemComponents {
            damage: Some(459),
            max_stack_size: Some(64),
            max_damage: Some(13),
            unbreakable: Some(true),
            ..Default::default()
        };

        let hashed = hash_stack(&item).expect("non-empty stack hashes to Some");
        let added: std::collections::HashMap<i32, i32> = hashed.added_components.into_iter().collect();

        // Values taken verbatim from DataComponentHashers.testHashing() in upstream Geyser.
        assert_eq!(added.get(&(DataComponentType::Damage as i32)), Some(&1211405277));
        assert_eq!(added.get(&(DataComponentType::MaxStackSize as i32)), Some(&733160003));
        assert_eq!(added.get(&(DataComponentType::MaxDamage as i32)), Some(&-801733367));
        assert_eq!(added.get(&(DataComponentType::Unbreakable as i32)), Some(&-982207288));
        assert_eq!(added.len(), 4);
    }

    #[test]
    fn unsupported_component_is_omitted_not_faked() {
        let mut item = GeyserItemStack::new(1, 1);
        *item.components_mut() = ItemComponents {
            custom_name: Some("Excalibur".to_string()),
            ..Default::default()
        };

        let hashed = hash_stack(&item).expect("non-empty stack hashes to Some");
        // custom_name has no verified hasher yet (needs the Adventure Component model) -
        // it must not appear in added_components with a fabricated value.
        assert!(hashed.added_components.is_empty());
    }
}
