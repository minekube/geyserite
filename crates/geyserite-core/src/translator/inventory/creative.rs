//! Requests of players in creative mode, which own their inventory: instead of clicks, the
//! server is told what the slots contain afterwards.
//!
//! Ported from: org/geysermc/geyser/translator/inventory/PlayerInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/PlayerInventoryTranslator.java

use std::collections::BTreeSet;

use bedrock_protocol_rs::packet::{ItemStackRequestAction, ItemStackRequestSlotData};

use super::bundle::handle_bundle;
use super::request::{container_of, ensure, is_cursor, Rejected, RequestPlan, WindowView};
use crate::inventory::click::ClickInventory;
use crate::inventory::{can_stack, ContainerSlotType, GeyserItemStack};

/// The slot of an item that is still in the creative inventory
const CREATED_ITEM_SLOT: u8 = 50;

#[derive(Default)]
pub struct CreativePlan {
    /// The slots Java has to hear about
    pub affected: BTreeSet<i32>,
    pub dropped: Vec<GeyserItemStack>,
    /// The client has to receive all items again, as only that tells it the id of a new bundle
    pub new_bundle: bool,
}

pub enum CreativeRequest<'a> {
    Direct(CreativePlan),
    Bundle(Box<RequestPlan<'a>>),
}

/// The place of an item: a slot, or the cursor
type Place = Option<i32>;

fn place(window: &WindowView, slot: &ItemStackRequestSlotData) -> Place {
    (!is_cursor(slot)).then(|| window.java_slot(slot))
}

fn get(window: &WindowView, place: Place) -> GeyserItemStack {
    place.map_or_else(|| window.cursor(), |slot| window.item(slot))
}

fn set(window: &WindowView, place: Place, item: GeyserItemStack) {
    let item = if item.is_empty() { GeyserItemStack::EMPTY } else { item };
    match place {
        Some(slot) => window.set_item(slot, item),
        None => window.set_cursor(item),
    }
}

fn take(window: &WindowView, place: Place, amount: i32) {
    let mut item = get(window, place);
    item.sub(amount);
    set(window, place, item);
}

fn is_crafting_grid(slot: &ItemStackRequestSlotData) -> bool {
    container_of(slot) == ContainerSlotType::CraftingInput
}

/// Ported from: `PlayerInventoryTranslator.translateRequest`
pub fn plan_creative_request<'a>(
    window: &'a WindowView<'a>,
    actions: &[ItemStackRequestAction],
) -> Result<CreativeRequest<'a>, Rejected> {
    let mut plan = CreativePlan::default();
    // The 2x2 grid can't be used in creative mode
    let ensure_usable = |slots: &[&ItemStackRequestSlotData]| {
        ensure(slots.iter().all(|slot| window.check_net_id(slot)))?;
        if slots.iter().any(|slot| is_crafting_grid(slot)) {
            return Err(Rejected::Expected);
        }
        Ok(())
    };

    for action in actions {
        match action {
            ItemStackRequestAction::Take { count, source, destination }
            | ItemStackRequestAction::Place { count, source, destination } => {
                ensure_usable(&[source, destination])?;
                if let Some(bundle) = handle_bundle(window, actions) {
                    return bundle.map(|plan| CreativeRequest::Bundle(Box::new(plan)));
                }
                let (from, to) = (place(window, source), place(window, destination));
                let count = i32::from(*count);
                if from != to {
                    let item = get(window, from);
                    let mut target = get(window, to);
                    if target.is_empty() {
                        target = item.copy_with_amount(count);
                    } else {
                        ensure(can_stack(&item, &target))?;
                        target.add(count);
                    }
                    set(window, to, target);
                    take(window, from, count);
                }
                plan.affected.extend(from.into_iter().chain(to));
            }
            ItemStackRequestAction::Swap { source, destination } => {
                ensure_usable(&[source, destination])?;
                let (from, to) = (place(window, source), place(window, destination));
                let (item, target) = (get(window, from), get(window, to));
                set(window, to, item);
                set(window, from, target);
                plan.affected.extend(from.into_iter().chain(to));
            }
            ItemStackRequestAction::Drop { count, source, .. } => {
                ensure_usable(&[source])?;
                let from = place(window, source);
                let item = get(window, from);
                ensure(!item.is_empty())?;
                plan.dropped.push(item.copy_with_amount(i32::from(*count)));
                take(window, from, i32::from(*count));
                plan.affected.extend(from);
            }
            ItemStackRequestAction::Destroy { count, source } => {
                ensure_usable(&[source])?;
                let from = place(window, source);
                take(window, from, i32::from(*count));
                plan.affected.extend(from);
            }
            _ => return Err(Rejected::Invalid),
        }
    }
    Ok(CreativeRequest::Direct(plan))
}

/// An item is taken out of the creative inventory
///
/// Ported from: `PlayerInventoryTranslator.translateCreativeRequest`
pub fn plan_creative_item(
    window: &WindowView,
    actions: &[ItemStackRequestAction],
) -> Result<CreativePlan, Rejected> {
    #[derive(PartialEq)]
    enum State {
        Start,
        Item,
        Results,
        Transfer,
    }

    let mut plan = CreativePlan::default();
    let mut state = State::Start;
    let mut item = GeyserItemStack::EMPTY;

    for action in actions {
        match action {
            ItemStackRequestAction::CraftCreative { creative_item_network_id, .. } => {
                ensure(state == State::Start)?;
                state = State::Item;
                item = (*creative_item_network_id as usize)
                    .checked_sub(1)
                    .and_then(|index| window.info.creative_item(index))
                    .ok_or(Rejected::Invalid)?;
            }
            ItemStackRequestAction::CraftResultsDeprecated { .. } => {
                ensure(state == State::Item)?;
                state = State::Results;
            }
            ItemStackRequestAction::Destroy { source, .. } => {
                ensure(state == State::Results)?;
                // Assume all creative destroy requests will empty the slot
                let slot = window.java_slot(source);
                window.set_item(slot, GeyserItemStack::EMPTY);
                plan.affected.insert(slot);
            }
            ItemStackRequestAction::Take { count, source, destination }
            | ItemStackRequestAction::Place { count, source, destination } => {
                ensure(matches!(state, State::Results | State::Transfer))?;
                state = State::Transfer;
                ensure(container_of(source) == ContainerSlotType::CreatedOutput)?;
                let to = place(window, destination);
                let mut target = get(window, to);
                if target.is_empty() {
                    target = item.copy_with_amount(i32::from(*count));
                    plan.new_bundle = target.bundle_data().is_some();
                } else {
                    target.add(i32::from(*count));
                }
                set(window, to, target);
                plan.affected.extend(to);
            }
            ItemStackRequestAction::Drop { count, source, .. } => {
                // Can be replicated on mobile by clicking from the creative menu to outside it
                ensure(
                    state == State::Results
                        && container_of(source) == ContainerSlotType::CreatedOutput
                        && source.slot == CREATED_ITEM_SLOT,
                )?;
                plan.dropped.push(item.copy_with_amount(i32::from(*count)));
            }
            _ => return Err(Rejected::Invalid),
        }
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::{
        CreativeContentPacket, ItemComponentPacket, ItemStackRequest, ItemStackRequestPacket, ItemStackResponsePacket,
        ItemStackResponseStatus, VersionedPacket,
    };
    use geyserite_protocol_java::data::ResourceKey;
    use geyserite_protocol_java::packets::serverbound::ServerboundSetCreativeModeSlotPacket;
    use geyserite_protocol_java::MinecraftPacket;

    use super::*;
    use crate::inventory::InventoryHolderRef;
    use crate::session::GeyserSession;
    use crate::translator::inventory::request::RequestInfo;
    use bedrock_protocol_rs::packet::CreativeItemData;
    use bytes::BytesMut;
    use std::collections::HashMap;
    use ContainerSlotType as C;
    use ItemStackRequestAction as A;

    const HOTBAR: usize = 36;

    struct Player {
        session: GeyserSession,
    }

    impl Player {
        async fn new() -> Self {
            crate::registry::Registries::load();
            let session = GeyserSession::for_test().await;
            session.set_game_mode(1);
            Self { session }
        }

        fn id(&self, item: &str) -> i32 {
            self.session.item_mappings().get_by_identifier(item).unwrap().java_id
        }

        fn give(&self, slot: usize, item: &str, amount: i32) {
            self.session.set_player_inventory_item(slot, GeyserItemStack::new(self.id(item), amount));
        }

        /// The actions that take an item out of the creative inventory begin with these
        fn picks(&self, item: &str) -> Vec<A> {
            let id = self.id(item);
            let index = (0..)
                .map_while(|index| self.session.creative_item(index))
                .position(|item| item.java_id() == id)
                .unwrap();
            vec![
                A::CraftCreative {
                    creative_item_network_id: index as u32 + 1,
                    number_of_requested_crafts: 1,
                },
                A::CraftResultsDeprecated { result_items: vec![], times_crafted: 1 },
            ]
        }

        /// Whether the request is fine, and what Java hears of it: slots with item and amount
        fn send(&self, actions: Vec<A>) -> (bool, Vec<(i16, i32, i32)>) {
            let request = ItemStackRequest::new(1, actions);
            self.session.translate_requests(&InventoryHolderRef::Player, &[request]);
            let response = self.session.take_sent::<ItemStackResponsePacket>().remove(0);
            let sent = std::mem::take(&mut *self.session.sent_java_packets.lock())
                .into_iter()
                .map(|(id, mut bytes)| {
                    assert_eq!(id, ServerboundSetCreativeModeSlotPacket::PACKET_ID);
                    let packet =
                        ServerboundSetCreativeModeSlotPacket::deserialize(&mut bytes).unwrap();
                    let item = packet.clicked_item;
                    (packet.slot, if item.count == 0 { 0 } else { item.item_id }, item.count)
                })
                .collect();
            (response.entries[0].result == ItemStackResponseStatus::Ok, sent)
        }

        /// The item and amount in a slot, or in the cursor
        fn has(&self, place: Place) -> (i32, i32) {
            let inventory = self.session.player_inventory();
            let inventory = inventory.read();
            let item = match place {
                Some(slot) => inventory.get_item(slot as usize),
                None => inventory.cursor(),
            };
            if item.is_empty() { (0, 0) } else { (item.java_id(), item.amount()) }
        }
    }

    /// A slot whose content the client doesn't claim to know
    fn slot(container: C, slot: u8) -> ItemStackRequestSlotData {
        ItemStackRequestSlotData::new(container, slot, 1)
    }

    fn created() -> ItemStackRequestSlotData {
        slot(C::CreatedOutput, CREATED_ITEM_SLOT)
    }

    fn take(count: u8, source: ItemStackRequestSlotData, destination: ItemStackRequestSlotData) -> A {
        A::Take { count, source, destination }
    }

    fn drop(count: u8, source: ItemStackRequestSlotData) -> A {
        A::Drop { count, source, randomly: false }
    }

    const REJECTED: (bool, Vec<(i16, i32, i32)>) = (false, vec![]);

    #[tokio::test]
    async fn items_come_out_of_the_creative_menu() {
        let player = Player::new().await;
        let stone = player.id("minecraft:stone");
        let pick = |count, to| {
            let mut actions = player.picks("minecraft:stone");
            actions.push(take(count, created(), to));
            player.send(actions)
        };
        assert_eq!(pick(64, slot(C::Cursor, 0)), (true, vec![]), "Java doesn't know the cursor");
        assert_eq!(player.has(None), (stone, 64));

        assert_eq!(pick(2, slot(C::Hotbar, 2)), (true, vec![(38, stone, 2)]));
        assert_eq!(pick(3, slot(C::Hotbar, 2)), (true, vec![(38, stone, 5)]), "on top of them");
        assert_eq!(player.has(Some(38)), (stone, 5));
    }

    /// A client that lacks an item sees another one instead. Taking that one out of the menu has to give what the
    /// menu says, not what it stands for.
    #[tokio::test]
    async fn old_clients_get_what_their_menu_shows() {
        const TWENTY_SIX_FORTY: &[&str] =
            &["granite_slab", "azalea_leaves", "pale_oak_shelf", "zombie_spawn_egg", "pointed_dripstone", "quartz_bricks"];
        const TWENTY_SIX_FIFTY: &[&str] = &["zombie_spawn_egg", "pointed_dripstone", "quartz_bricks", "diorite_wall"];
        const TWENTY_SIX_SIXTY: &[&str] = &["quartz_bricks", "diorite_slab", "music_disc_wait", "snowball"];
        const TWENTY_SIX_SEVENTY: &[&str] =
            &["quartz_bricks", "snow_bricks", "zombie_spawn_egg", "frostbite_spawn_egg", "snowball", "ice_ball"];

        // What everything in the menu is, by its Bedrock identifier, damage and tag
        let mut newest = HashMap::new();
        for (protocol, game_version, items) in [
            (2259, "1.26.70", TWENTY_SIX_SEVENTY),
            (2225, "1.26.60", TWENTY_SIX_SIXTY),
            (2193, "1.26.50", TWENTY_SIX_FIFTY),
            (2169, "1.26.45", TWENTY_SIX_FORTY),
            (2168, "1.26.44", TWENTY_SIX_FORTY),
            (2168, "1.26.40", TWENTY_SIX_FORTY),
        ] {
            let session = GeyserSession::for_test_with(protocol, game_version).await;
            session.set_game_mode(1);
            let player = Player { session };
            // The client knows nothing but these two packets
            player.session.connect();
            let names = player.session.take_sent::<ItemComponentPacket>().remove(0).items;
            let names: HashMap<_, _> =
                names.into_iter().map(|item| (i32::from(item.runtime_id), item.identifier)).collect();
            let menu = player.session.take_sent::<CreativeContentPacket>().remove(0).contents;

            for item in items {
                let identifier = format!("minecraft:{item}");
                let shown = |entry: &&CreativeItemData| names[&entry.item.runtime_id] == identifier;
                let entry = menu.iter().find(shown).unwrap_or_else(|| panic!("{game_version} has no {item}"));
                let request = ItemStackRequestPacket::with_requests(vec![ItemStackRequest::new(
                    1,
                    vec![
                        A::CraftCreative { creative_item_network_id: entry.net_id, number_of_requested_crafts: 1 },
                        A::CraftResultsDeprecated { result_items: vec![], times_crafted: 1 },
                        take(3, created(), slot(C::Hotbar, 2)),
                    ],
                )]);
                let codec = player.session.upstream().read().codec_version();
                let mut bytes = BytesMut::new();
                request.serialize(&mut bytes, codec).unwrap();
                let mut bytes = bytes.freeze();
                let request = ItemStackRequestPacket::deserialize(&mut bytes, codec).unwrap().requests.remove(0);
                assert!(bytes.is_empty(), "{game_version}");

                player.give(HOTBAR + 2, "minecraft:air", 0);
                let expected = (true, vec![(38, player.id(&identifier), 3)]);
                assert_eq!(player.send(request.actions), expected, "{game_version} {item}");
            }

            for (index, entry) in menu.into_iter().enumerate() {
                let item = player.session.creative_item(index).unwrap().java_id();
                let key = (names[&entry.item.runtime_id].clone(), entry.item.damage, entry.item.nbt_data);
                // Newer versions have everything that older ones have
                let same = if protocol == 2259 { *newest.entry(key.clone()).or_insert(item) } else { newest[&key] };
                assert_eq!(item, same, "{game_version} {key:?}");
            }
        }
    }

    #[tokio::test]
    async fn an_item_of_the_menu_replaces_another() {
        let player = Player::new().await;
        player.give(HOTBAR, "minecraft:dirt", 30);
        let mut actions = player.picks("minecraft:stone");
        // However many it says
        actions.push(A::Destroy { count: 1, source: slot(C::Hotbar, 0) });
        actions.push(take(1, created(), slot(C::Hotbar, 0)));
        assert_eq!(player.send(actions), (true, vec![(36, player.id("minecraft:stone"), 1)]));
    }

    #[tokio::test]
    async fn an_item_of_the_menu_can_be_dropped() {
        let player = Player::new().await;
        let mut actions = player.picks("minecraft:stone");
        actions.push(drop(5, created()));
        assert_eq!(player.send(actions), (true, vec![(-1, player.id("minecraft:stone"), 5)]));
    }

    /// Where an item was already placed ("too late"), it stays in the inventory in Java, although the client
    /// hears that nothing happened. Here nothing really happens.
    #[tokio::test]
    async fn the_steps_out_of_the_menu_have_an_order() {
        let player = Player::new().await;
        player.give(HOTBAR, "minecraft:dirt", 30);
        let [pick, results] = <[A; 2]>::try_from(player.picks("minecraft:stone")).unwrap();
        let place = || take(1, created(), slot(C::Hotbar, 1));
        let destroy = || A::Destroy { count: 1, source: slot(C::Hotbar, 0) };
        let unknown = |creative_item_network_id| A::CraftCreative {
            creative_item_network_id,
            number_of_requested_crafts: 1,
        };
        for (why, actions) in [
            ("no results", vec![pick.clone(), place()]),
            ("two items", vec![pick.clone(), pick.clone()]),
            ("two results", vec![pick.clone(), results.clone(), results.clone()]),
            ("destroyed too early", vec![pick.clone(), destroy()]),
            ("destroyed too late", vec![pick.clone(), results.clone(), place(), destroy()]),
            ("dropped too early", vec![pick.clone(), drop(1, created())]),
            ("dropped too late", vec![pick.clone(), results.clone(), place(), drop(1, created())]),
            ("no item 0", vec![unknown(0), results.clone(), place()]),
            ("not so many items", vec![unknown(u32::MAX), results.clone(), place()]),
            (
                "of a slot",
                vec![pick.clone(), results.clone(), take(1, slot(C::Hotbar, 0), slot(C::Hotbar, 1))],
            ),
            ("dropped of a slot", vec![pick.clone(), results.clone(), drop(1, slot(C::Hotbar, 0))]),
            (
                "another action",
                vec![
                    pick,
                    results,
                    A::Swap { source: slot(C::Hotbar, 0), destination: slot(C::Hotbar, 1) },
                ],
            ),
        ] {
            assert_eq!(player.send(actions), REJECTED, "{why}");
            assert_eq!(player.has(Some(36)), (player.id("minecraft:dirt"), 30), "{why}");
            assert_eq!(player.has(Some(37)), (0, 0), "{why}");
        }
    }

    /// Only the refresh tells the client which id its new bundle has
    #[tokio::test]
    async fn a_new_bundle_is_sent_again() {
        let player = Player::new().await;
        let mut actions = player.picks("minecraft:bundle");
        actions.push(take(1, created(), slot(C::Hotbar, 0)));
        let bundle = player.id("minecraft:bundle");
        let bundles = HashMap::from([(ResourceKey::minecraft("bundles"), vec![bundle])]);
        let tags = HashMap::from([(ResourceKey::minecraft("item"), bundles)]);
        player.session.java_registry_cache().load_tags(tags);
        assert_eq!(player.send(actions), (false, vec![(36, bundle, 1)]));
        assert_eq!(player.has(Some(36)), (bundle, 1));
    }

    #[tokio::test]
    async fn java_hears_what_slots_contain_afterwards() {
        let player = Player::new().await;
        let (stone, dirt) = (player.id("minecraft:stone"), player.id("minecraft:dirt"));
        player.give(HOTBAR, "minecraft:stone", 10);
        let hotbar = |number| slot(C::Hotbar, number);

        let place = |count, source, destination| A::Place { count, source, destination };
        assert_eq!(
            player.send(vec![place(4, hotbar(0), hotbar(1))]),
            (true, vec![(36, stone, 6), (37, stone, 4)])
        );
        assert_eq!(
            player.send(vec![place(6, hotbar(0), hotbar(1))]),
            (true, vec![(36, 0, 0), (37, stone, 10)])
        );
        assert_eq!(player.send(vec![place(3, hotbar(1), hotbar(1))]), (true, vec![(37, stone, 10)]));
        assert_eq!(
            player.send(vec![take(3, hotbar(1), slot(C::Cursor, 0))]),
            (true, vec![(37, stone, 7)])
        );
        assert_eq!(player.has(None), (stone, 3));

        player.give(HOTBAR, "minecraft:dirt", 5);
        assert_eq!(
            player.send(vec![A::Swap { source: hotbar(0), destination: slot(C::Cursor, 0) }]),
            (true, vec![(36, stone, 3)])
        );
        assert_eq!(player.has(None), (dirt, 5));

        assert_eq!(player.send(vec![drop(2, hotbar(1))]), (true, vec![(-1, stone, 2), (37, stone, 5)]));
        assert_eq!(
            player.send(vec![A::Destroy { count: 5, source: hotbar(1) }]),
            (true, vec![(37, 0, 0)])
        );
    }

    #[tokio::test]
    async fn requests_that_do_not_fit_change_nothing() {
        let player = Player::new().await;
        player.give(HOTBAR, "minecraft:stone", 10);
        player.give(HOTBAR + 1, "minecraft:dirt", 10);
        let hotbar = |number| slot(C::Hotbar, number);
        let unknown = ItemStackRequestSlotData::new(C::Hotbar, 0, 9999);
        for (why, action) in [
            ("they don't stack", take(1, hotbar(0), hotbar(1))),
            ("nothing to drop", drop(1, hotbar(2))),
            ("another item than the client thinks", take(1, unknown.clone(), hotbar(2))),
            ("also for these", A::Destroy { count: 1, source: unknown }),
            ("the grid doesn't work", take(1, hotbar(0), slot(C::CraftingInput, 28))),
            ("not in creative mode", A::Consume { count: 1, source: hotbar(0) }),
        ] {
            assert_eq!(player.send(vec![action]), REJECTED, "{why}");
            assert_eq!(player.has(Some(36)), (player.id("minecraft:stone"), 10), "{why}");
            assert_eq!(player.has(Some(37)), (player.id("minecraft:dirt"), 10), "{why}");
        }
    }
}
