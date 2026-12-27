//! The components of items that lie in an inventory
//!
//! The client has these items already, so nobody looks at them again before a click or a change. Those
//! that a server changes all the time stay in memory, as in animated menus.
//!
//! No Java counterpart: there a stack always has its components at hand.

use bytes::{Bytes, BytesMut};
use geyserite_protocol_java::data::{read_data_component_patch, write_data_component_patch, DataComponents};

#[cfg(test)]
use crate::inventory::GeyserItemStack;
use crate::util::byte_store::StoredBytes;

/// With fewer bytes they need more memory in the store than they do like this
const WORTH_STORING: usize = 128;

/// The components of a stack on top of the default ones of its item
#[derive(Debug, Clone)]
pub(super) enum ItemComponents {
    Loaded(DataComponents, Age),
    /// Written as for the Java server
    Stored(StoredBytes),
}

/// How long nobody has changed components
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Age {
    New,
    /// Since [`ItemComponents::store_if_old`] came by
    Old,
    /// It isn't possible to store these, or not worth it
    Stays,
    /// A broken disk lost what was in there before
    Lost,
}

impl From<DataComponents> for ItemComponents {
    fn from(components: DataComponents) -> Self {
        Self::Loaded(components, Age::New)
    }
}

impl ItemComponents {
    pub fn get(&self) -> DataComponents {
        match self {
            // The copy shares the values
            Self::Loaded(components, _) => components.clone(),
            Self::Stored(bytes) => read(bytes).unwrap_or_default(),
        }
    }

    /// The same, but in memory
    pub fn loaded(&self) -> Self {
        match self {
            Self::Loaded(components, age) => Self::Loaded(components.clone(), *age),
            Self::Stored(bytes) => read(bytes).map_or(Self::Loaded(DataComponents::new(), Age::Lost), Self::from),
        }
    }

    /// Whether they are missing, so that nobody may tell the server that the item has none
    pub fn are_lost(&self) -> bool {
        match self {
            Self::Loaded(_, age) => *age == Age::Lost,
            Self::Stored(bytes) => bytes.read().is_none(),
        }
    }

    pub fn get_mut(&mut self) -> &mut DataComponents {
        if let Self::Stored(_) = self {
            *self = self.loaded();
        }
        match self {
            Self::Loaded(components, age) => {
                if *age != Age::Lost {
                    *age = Age::New;
                }
                components
            }
            Self::Stored(_) => unreachable!("they were just loaded"),
        }
    }

    /// Stores them if nobody changed them since the last call
    pub fn store_if_old(&mut self) {
        match self {
            Self::Loaded(_, age @ Age::New) => *age = Age::Old,
            Self::Loaded(_, Age::Old) => self.store(),
            Self::Loaded(_, Age::Stays | Age::Lost) | Self::Stored(_) => {}
        }
    }

    /// Only keeps a number in here if the components are large. All items with the same ones share it.
    fn store(&mut self) {
        let Self::Loaded(components, age) = self else { return };
        *age = Age::Stays;
        let mut bytes = BytesMut::new();
        write_data_component_patch(&mut bytes, components, false);
        if bytes.len() < WORTH_STORING {
            return;
        }
        // An extension or a client can make up some that can't be read again
        let is_same = read_data_component_patch(&mut bytes.clone().freeze()).is_ok_and(|read| read == *components);
        if is_same {
            *self = Self::Stored(StoredBytes::new(&bytes));
        }
    }
}

/// `None` if a broken disk lost them. The item is still there then, it only lacks its name and everything
/// else that the server gave it, until the server sends it again. The server must not hear of that.
fn read(bytes: &StoredBytes) -> Option<DataComponents> {
    let mut bytes = Bytes::copy_from_slice(&bytes.read()?);
    Some(read_data_component_patch(&mut bytes).expect("they were read before"))
}

/// This never waits for the disk: equal components are always written as the same bytes, and those always
/// have the same number.
impl PartialEq for ItemComponents {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Loaded(own, _), Self::Loaded(others, _)) => own == others,
            (Self::Stored(own), Self::Stored(others)) => own == others,
            (Self::Stored(stored), Self::Loaded(loaded, _)) | (Self::Loaded(loaded, _), Self::Stored(stored)) => {
                let mut loaded = Self::from(loaded.clone());
                loaded.store();
                matches!(loaded, Self::Stored(number) if number == *stored)
            }
        }
    }
}

#[cfg(test)]
impl crate::inventory::Inventory {
    /// As if nobody had looked at the items for a while in a small container. Returns how many it were.
    pub(crate) fn move_components_to_file(&self) -> usize {
        let components = self.items().iter().filter_map(|stack| stack.components.as_ref());
        let stored =
            components.filter_map(|it| if let ItemComponents::Stored(bytes) = it { Some(bytes) } else { None });
        stored.inspect(|bytes| bytes.move_to_file()).count()
    }
}

#[cfg(test)]
impl GeyserItemStack {
    /// The same after its components were in a file that can't be read anymore
    pub(crate) fn with_lost_components(mut self) -> Self {
        (0..2).for_each(|_| self.store_old_components());
        let Some(ItemComponents::Stored(bytes)) = &self.components else { panic!("{self:?} isn't stored") };
        bytes.lose();
        self
    }
}

#[cfg(test)]
mod tests {
    use geyserite_protocol_java::data::{DataComponentType, DataComponentValue, ItemStackTemplate};
    use nbtx::Value;

    use super::*;
    use crate::inventory::Inventory;
    use crate::session::cache::{BundleData, ComponentCache};
    use crate::test_allocator::{is_alone, kept};

    fn rich(lines: usize, damage: i32) -> DataComponents {
        let line = |number| format!(r#"{{"text":"Line {number}","color":"gold","italic":false}}"#);
        let mut components = DataComponents::new();
        components.set_custom_name(r#"{"text":"Sword","color":"red"}"#.to_string());
        components.set_damage(damage);
        components.put(DataComponentType::Lore, DataComponentValue::StringList((0..lines).map(line).collect()));
        components.mark_removed(DataComponentType::Rarity);
        // The texts are written in another way after they were received
        let mut bytes = BytesMut::new();
        write_data_component_patch(&mut bytes, &components, false);
        read_data_component_patch(&mut bytes.freeze()).unwrap()
    }

    fn can_stack(one: &GeyserItemStack, other: &GeyserItemStack) -> bool {
        crate::inventory::can_stack(one, other, &ComponentCache::new())
    }

    fn wait(inventory: &mut Inventory) {
        (0..2).for_each(|_| inventory.store_old_components());
    }

    fn is_stored(stack: &GeyserItemStack) -> bool {
        matches!(stack.components, Some(ItemComponents::Stored(_)))
    }

    #[test]
    fn a_stored_stack_is_the_same_as_before() {
        const SWORD: i32 = 1;
        let before = GeyserItemStack::with_data_components(SWORD, 3, rich(10, 7));
        let mut inventory = Inventory::new(0, 3, None);
        inventory.set_item(1, before.clone());
        inventory.store_old_components();
        assert!(!is_stored(inventory.get_item(1)));
        inventory.store_old_components();
        let after = inventory.get_item(1);

        assert!(is_stored(after) && !is_stored(&before));
        assert_eq!(inventory.move_components_to_file(), 1);
        assert_eq!((after, after.content_hash()), (&before, before.content_hash()));
        assert!(can_stack(after, &before) && can_stack(after, &after.clone()));
        assert_eq!(after.component_patch(), before.component_patch());
        assert_eq!(after.to_java(2).data_components, before.to_java(2).data_components);
        for component in DataComponentType::VALUES {
            assert_eq!(after.component(*component), before.component(*component), "{}", component.key());
            assert_eq!(after.has_component(*component), before.has_component(*component));
        }

        let mut changed = after.clone();
        changed.components_mut().set_damage(8);
        assert!(!is_stored(&changed) && !can_stack(&changed, after));
        assert_eq!(changed.component_patch(), Some(rich(10, 8)));
        assert_eq!(after.component_patch(), Some(rich(10, 7)));
    }

    /// Otherwise equal items don't stack, and are sent again
    #[test]
    fn equal_components_have_the_same_number() {
        let compound = |names: &mut dyn Iterator<Item = usize>, inner: Value| {
            let entries = names.map(|number| (format!("a name of a plugin {number}"), inner.clone()));
            Value::Compound(entries.collect())
        };
        let with = |is_reversed: bool| {
            let names = || -> Box<dyn Iterator<Item = usize>> {
                if is_reversed {
                    Box::new((0..20).rev())
                } else {
                    Box::new(0..20)
                }
            };
            let nested = compound(&mut names(), Value::List(vec![compound(&mut names(), Value::Int(1))]));
            type Change = Box<dyn Fn(&mut DataComponents)>;
            let mut parts: Vec<Change> = vec![
                Box::new(move |it| it.put(DataComponentType::CustomData, DataComponentValue::Nbt((&nested).into()))),
                Box::new(|it| it.set_damage(3)),
                Box::new(|it| it.mark_removed(DataComponentType::Rarity)),
                Box::new(|it| it.mark_removed(DataComponentType::Lore)),
                Box::new(|it| it.put(DataComponentType::MinimumAttackCharge, DataComponentValue::Float(0.5))),
            ];
            if is_reversed {
                parts.reverse();
            }
            let mut components = DataComponents::new();
            parts.iter().for_each(|change| change(&mut components));
            components
        };
        let stored = |components: DataComponents| {
            let mut inventory = Inventory::new(0, 1, None);
            inventory.set_item(0, GeyserItemStack::with_data_components(1, 1, components));
            wait(&mut inventory);
            assert!(is_stored(inventory.get_item(0)));
            inventory.get_item(0).clone()
        };
        let (one, other) = (stored(with(false)), stored(with(true)));
        assert_eq!(one, other);
        assert!(can_stack(&one, &other));
        // The same with one that was just received
        assert_eq!(one, GeyserItemStack::with_data_components(1, 1, with(true)));

        let changed = |change: &dyn Fn(&mut DataComponents)| {
            let mut components = with(false);
            change(&mut components);
            stored(components)
        };
        // It isn't the same whether a component is removed or was never there
        assert_ne!(one, changed(&|it| it.mark_removed(DataComponentType::ItemName)));
        // Java compares these two like this as well, as `Float.equals` does
        let charge =
            |value| changed(&|it| it.put(DataComponentType::MinimumAttackCharge, DataComponentValue::Float(value)));
        assert_ne!(charge(0.0), charge(-0.0));
    }

    #[test]
    fn an_item_with_lost_components_stays_one() {
        let item = GeyserItemStack::with_data_components(1, 3, rich(10, 90)).with_lost_components();
        assert!(item.has_lost_components() && item.loaded().has_lost_components());
        assert_eq!((item.java_id(), item.amount(), item.component_patch()), (1, 3, Some(DataComponents::new())));
        // Also if something is changed or copied
        let mut changed = item;
        changed.components_mut().set_damage(5);
        (0..3).for_each(|_| changed.store_old_components());
        assert!(changed.clone().has_lost_components());
        let mut bundle = GeyserItemStack::new(2, 1);
        bundle.set_bundle_data(Some(BundleData::with_contents(vec![changed])));
        assert!(bundle.has_lost_components());
        assert!(!GeyserItemStack::with_data_components(1, 3, rich(10, 91)).has_lost_components());
        assert!(!GeyserItemStack::new(1, 1).has_lost_components());
        // The server sends it again
        let again = GeyserItemStack::with_data_components(1, 3, rich(10, 90));
        assert!(!again.has_lost_components());
    }

    /// A server that changes an item all the time pays nothing for this
    #[test]
    fn components_that_change_all_the_time_stay_in_memory() {
        let mut inventory = Inventory::new(0, 1, None);
        for damage in 0..10 {
            inventory.set_item(0, GeyserItemStack::with_data_components(1, 1, rich(10, damage)));
            inventory.store_old_components();
            assert!(!is_stored(inventory.get_item(0)));
        }
        inventory.store_old_components();
        assert!(is_stored(inventory.get_item(0)));
    }

    #[test]
    fn small_components_and_those_that_cannot_be_read_again_stay() {
        let mut inventory = Inventory::new(0, 2, None);
        let mut small = DataComponents::new();
        small.set_damage(3);
        inventory.set_item(0, GeyserItemStack::with_data_components(1, 1, small.clone()));
        // It is not equal to itself
        let mut broken = rich(10, 0);
        broken.put(DataComponentType::MinimumAttackCharge, DataComponentValue::Float(f32::NAN));
        inventory.set_item(1, GeyserItemStack::with_data_components(1, 1, broken));
        wait(&mut inventory);
        assert!(inventory.items().iter().all(|stack| !is_stored(stack)));
        assert_eq!(inventory.get_item(0).component_patch(), Some(small));
    }

    /// 41 items as on a role-playing server, for 20 players who have the same
    #[test]
    fn equal_items_in_inventories_need_little_memory() {
        if !is_alone("inventory::stored_components::tests::equal_items_in_inventories_need_little_memory") {
            return;
        }
        assert_eq!(size_of::<GeyserItemStack>(), 40);
        let stack = |slot| {
            GeyserItemStack::from_template(&ItemStackTemplate {
                item_id: 1,
                count: 1,
                data_components: rich(20, 1000 + slot as i32),
            })
        };
        let inventory = || {
            let mut inventory = Inventory::new(0, 41, None);
            (0..41).for_each(|slot| inventory.set_item(slot, stack(slot)));
            wait(&mut inventory);
            inventory
        };
        let _first = inventory();
        let mut inventories = Vec::new();
        let bytes = kept(|| inventories = (0..20).map(|_| inventory()).collect());
        assert!(inventories.iter().all(|inventory| inventory.items().iter().all(is_stored)));
        assert!(bytes / 20 < 4_000, "an inventory has {} bytes", bytes / 20);
    }
}
