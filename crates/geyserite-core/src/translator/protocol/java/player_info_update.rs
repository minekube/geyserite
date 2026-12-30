//! Keeps the player list up to date
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerInfoUpdateTranslator.java

use std::collections::HashSet;
use std::sync::Arc;

use geyserite_protocol_java::packets::clientbound::{ClientboundPlayerInfoUpdatePacket, PlayerListEntry};

use crate::entity::PlayerListing;
use crate::session::GeyserSession;
use crate::skin::manager::{build_entry_from_cached_skin, has_cached_skin, request_and_handle_skin_and_cape};
use crate::skin::{Avatar, Textures};
use crate::translator::PacketTranslator;
use crate::util::player_list_utils::{
    batch_send_player_list_add, batch_send_player_list_remove, should_limit_player_list_entries,
};

pub struct JavaPlayerInfoUpdateTranslator;

impl PacketTranslator<ClientboundPlayerInfoUpdatePacket> for JavaPlayerInfoUpdateTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundPlayerInfoUpdatePacket) {
        if let Some(list) = &session.extras().player_list {
            list.update(&packet);
        }
        if packet.actions.has_add_player() {
            for entry in &packet.entries {
                add_player(session, entry);
            }
        }
        // Java Geyser has no use for the other actions
        if packet.actions.has_update_listed() {
            update_listed(session, &packet.entries);
        }
    }
}

/// Reads the skin and cape of a player. `None` if there is something Java wouldn't accept.
fn textures(
    entry: &PlayerListEntry,
    parse: impl FnOnce(&str, Option<&str>) -> Result<Textures, String>,
) -> Option<Textures> {
    let Some(property) = entry.properties.iter().find(|property| property.name == "textures") else {
        return Some(Textures::default());
    };
    parse(&property.value, property.signature.as_deref())
        .inspect_err(|error| tracing::debug!("Can't use the textures of a player: {error}"))
        .ok()
}

fn add_player(session: &GeyserSession, entry: &PlayerListEntry) {
    let uuid = entry.profile_id;
    let player = session.player_entity();
    if uuid == player.base().uuid() {
        if let Some(name) = &entry.name {
            session.set_username(name.clone());
        }
        player.set_skin(session, textures(entry, |value, _| Textures::parse(value)));
        return;
    }
    if session.entity_cache().read().get_player(&uuid).is_some() {
        // Who is there already stays as they are
        return;
    }
    let textures = textures(entry, Textures::parse_signed).map(Arc::new);
    let geyser_id = session.entity_cache().read().next_entity_id();
    let player = Arc::new(PlayerListing::new(geyser_id, uuid, entry.name.clone(), textures));
    let added = session.entity_cache().write().add_player(player.clone());
    if added {
        session.scoreboard().player_registered(session, &player);
    }
}

/// A server can name a player any number of times in one packet. Java adds them each time and then
/// removes them each time, and the client ends up the same with the first of each. An entry has 17
/// bytes and becomes a skin of up to 40 KB, so the repeated ones must not be sent.
fn update_listed(session: &GeyserSession, entries: &[PlayerListEntry]) {
    let mut to_add = Vec::new();
    let mut to_remove = Vec::new();
    let (mut added, mut removed) = (HashSet::new(), HashSet::new());
    // They are listed with a default skin for now. Java leaves it at that until they spawn again, but only
    // forgets a skin after an hour. Here that can happen sooner, see `provider::MAX_SKINS`.
    let mut without_skin = Vec::new();
    let limited = should_limit_player_list_entries(session);
    for entry in entries {
        let uuid = entry.profile_id;
        // The own player isn't in there, as Java Geyser doesn't list it either
        let player = session.entity_cache().read().get_player(&uuid);
        let Some(player) = player else {
            tracing::debug!(
                "Ignoring player info update for unknown player: {}",
                crate::privacy::runtime_detail(&uuid)
            );
            continue;
        };
        if entry.listed && !limited {
            if added.insert(uuid) {
                let avatar = Avatar::listed(&player);
                to_add.push(build_entry_from_cached_skin(session, &avatar));
                if !has_cached_skin(session, &avatar) {
                    without_skin.push(avatar);
                }
            }
        } else if !entry.listed && player.is_listed() && removed.insert(uuid) {
            to_remove.push(player.tab_list_uuid());
        }
        player.set_listed(entry.listed);
    }

    if !to_add.is_empty() {
        batch_send_player_list_add(session, to_add);
    }
    // Who isn't there yet gets the skin with the spawn
    let visible = if without_skin.is_empty() { HashSet::new() } else { session.entity_cache().read().uuids() };
    for avatar in without_skin.into_iter().filter(|avatar| visible.contains(&avatar.uuid)) {
        request_and_handle_skin_and_cape(session, avatar);
    }
    if !to_remove.is_empty() {
        batch_send_player_list_remove(session, to_remove);
    }
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::{PlayerListAction, PlayerListPacket};
    use geyserite_protocol_java::packets::clientbound::{GameProfileProperty, PlayerListEntryAction};
    use uuid::Uuid;

    use super::*;
    use crate::auth::{AuthChainData, AuthPayloadKind, IdentityData};
    use crate::skin::{manager, provider, web::testing::textures_property};

    fn update(session: &GeyserSession, actions: u8, entry: PlayerListEntry) -> Vec<PlayerListAction> {
        let actions = PlayerListEntryAction::new(actions);
        let packet = ClientboundPlayerInfoUpdatePacket { actions, entries: vec![entry] };
        JavaPlayerInfoUpdateTranslator.translate(session, packet);
        session.take_sent::<PlayerListPacket>().into_iter().map(|packet| packet.action).collect()
    }

    fn entry(uuid: Uuid, listed: bool) -> PlayerListEntry {
        PlayerListEntry { name: Some("Alex".to_string()), listed, ..PlayerListEntry::new(uuid) }
    }

    const ADD: u8 = PlayerListEntryAction::ADD_PLAYER | PlayerListEntryAction::UPDATE_LISTED;

    #[tokio::test]
    async fn players_are_listed_with_a_skin_from_the_start() {
        let session = GeyserSession::for_test().await;
        let uuid = Uuid::from_u128(1);
        let sent = update(&session, ADD, entry(uuid, true));
        let [PlayerListAction::Add(added)] = sent.as_slice() else { panic!("{sent:?}") };
        assert_eq!((added[0].uuid, added[0].name.as_str()), (uuid, "Alex"));
        assert_eq!(added[0].skin.skin_data.len(), 64 * 64 * 4);
        let player = session.entity_cache().read().get_player(&uuid).unwrap();
        assert_eq!(added[0].entity_id, player.geyser_id() as i64);

        // Hidden from the list, for example by a vanish plugin
        let sent = update(&session, PlayerListEntryAction::UPDATE_LISTED, entry(uuid, false));
        assert!(matches!(sent.as_slice(), [PlayerListAction::Remove(removed)] if removed == &[uuid]));
        assert!(!player.is_listed());
        assert!(update(&session, PlayerListEntryAction::UPDATE_LISTED, entry(uuid, false)).is_empty());
    }

    /// It is added with the UUID that the client knows. The one that is removed right after is the
    /// UUID of the Java server, so the client keeps the entry.
    #[tokio::test]
    async fn the_own_player_gets_into_the_list_with_its_skin() {
        let session = Arc::new(GeyserSession::for_test().await);
        session.set_self_ref(&session);
        let uuid = Uuid::from_u128(4);
        session.player_entity().base().set_uuid(uuid);
        let client_uuid = Uuid::from_u128(5);
        session.set_auth_chain_data(AuthChainData {
            payload_kind: AuthPayloadKind::Token,
            identity: IdentityData { uuid: client_uuid, ..Default::default() },
            xbox_authed: false,
            chain: Vec::new(),
            token: None,
            client_data_jwt: String::new(),
        });
        session.set_uuid(uuid);
        let own = PlayerListEntry { properties: vec![], ..entry(uuid, true) };
        assert!(update(&session, PlayerListEntryAction::UPDATE_LISTED, own).is_empty());

        let shown = provider::determine_fallback_skin_data(uuid);
        manager::send_skin_packet(&session, &Avatar::own(&session), &shown);
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        let sent = session.take_sent::<PlayerListPacket>();
        let [PlayerListAction::Add(added), PlayerListAction::Remove(removed)] = [&sent[0].action, &sent[1].action]
        else {
            panic!("{sent:?}")
        };
        assert_eq!((added[0].name.as_str(), removed.as_slice()), (session.username().as_str(), &[uuid][..]));
        assert_eq!(added[0].uuid, client_uuid);
    }

    #[tokio::test]
    async fn a_player_who_is_named_many_times_is_sent_once() {
        let session = GeyserSession::for_test().await;
        let [one, other] = [3, 4].map(Uuid::from_u128);
        for player in [one, other] {
            update(&session, PlayerListEntryAction::ADD_PLAYER, entry(player, false));
        }
        let list = |entries: Vec<(Uuid, bool)>| {
            let packet = ClientboundPlayerInfoUpdatePacket {
                actions: PlayerListEntryAction::new(PlayerListEntryAction::UPDATE_LISTED),
                entries: entries.into_iter().map(|(uuid, listed)| entry(uuid, listed)).collect(),
            };
            JavaPlayerInfoUpdateTranslator.translate(&session, packet);
            let count = |packet: PlayerListPacket| match packet.action {
                PlayerListAction::Add(entries) => ("add", entries.len()),
                PlayerListAction::Remove(uuids) => ("remove", uuids.len()),
            };
            session.take_sent::<PlayerListPacket>().into_iter().map(count).collect::<Vec<_>>()
        };
        assert_eq!(list([(one, true), (other, true)].repeat(1000)), [("add", 2)]);
        assert_eq!(list([(one, false), (other, false)].repeat(1000)), [("remove", 2)]);
        // What Java sends last wins on the client, which is always that they are gone
        for order in [[true, false], [false, true]] {
            list(vec![(other, true)]);
            assert_eq!(list(order.map(|listed| (other, listed)).repeat(1000)), [("add", 1), ("remove", 1)]);
            let player = session.entity_cache().read().get_player(&other).unwrap();
            assert_eq!(player.is_listed(), order[1]);
        }
    }

    #[tokio::test]
    async fn who_is_seen_already_gets_a_skin_that_was_forgotten() {
        use crate::entity::PlayerEntity;
        use crate::skin::web::testing::answer_skin;

        let session = GeyserSession::shared_for_test().await;
        let textures = Textures::parse(&answer_skin("forgotten", [3, 2, 1, 255])).unwrap();
        let [seen, listed] = [5, 6].map(|id| {
            let player = PlayerEntity::new(
                id,
                Uuid::from_u128(id.into()),
                Some("Alex".into()),
                Some(Arc::new(textures.clone())),
            );
            let player = Arc::new(player);
            session.entity_cache().read().add_player_entity(player.clone());
            player
        });
        seen.send_player(&session);
        for player in [&listed, &seen] {
            let first = update(&session, PlayerListEntryAction::UPDATE_LISTED, entry(player.uuid(), true));
            assert!(
                matches!(&first[..], [PlayerListAction::Add(entries)] if entries[0].skin.skin_id.starts_with("geysermc:"))
            );
        }
        let PlayerListAction::Add(entries) = session.wait_for_sent::<PlayerListPacket>().await.action else { panic!() };
        assert_eq!((entries[0].uuid, &entries[0].skin.skin_data[..4]), (seen.uuid(), &[3, 2, 1, 255][..]));
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        assert!(session.take_sent::<PlayerListPacket>().is_empty(), "nobody sees the other one");
    }

    #[tokio::test]
    async fn long_lists_keep_their_order_in_several_packets() {
        let session = GeyserSession::for_test().await;
        let entries: Vec<_> = (1..=40)
            .map(|id| PlayerListEntry { name: Some(format!("Player{id}")), ..entry(Uuid::from_u128(id), true) })
            .collect();
        let packet =
            ClientboundPlayerInfoUpdatePacket { actions: PlayerListEntryAction::new(ADD), entries: entries.clone() };
        JavaPlayerInfoUpdateTranslator.translate(&session, packet);
        let added: Vec<_> = session
            .take_sent::<PlayerListPacket>()
            .into_iter()
            .map(|packet| match packet.action {
                PlayerListAction::Add(entries) => entries,
                PlayerListAction::Remove(uuids) => panic!("{uuids:?}"),
            })
            .collect();
        assert_eq!(added.iter().map(Vec::len).collect::<Vec<_>>(), [16, 16, 8]);
        for (sent, entry) in added.concat().iter().zip(&entries) {
            assert_eq!((sent.uuid, Some(&sent.name)), (entry.profile_id, entry.name.as_ref()));
            let looks = provider::determine_fallback_skin_data(entry.profile_id);
            assert_eq!(
                (&sent.skin.skin_data, &*sent.skin.skin_id),
                (&looks.skin.skin_data(), looks.skin.texture_url())
            );
            assert_eq!(sent.skin.skin_resource_patch, *looks.geometry.geometry_name);
            assert!(sent.skin.geometry_data.contains("geometry.humanoid"));
            assert!(sent.trusted_skin && sent.skin.trusted && sent.skin.override_arm_size);
        }
    }

    #[tokio::test]
    async fn only_the_own_skin_needs_no_signature() {
        let session = GeyserSession::for_test().await;
        let property =
            GameProfileProperty { name: "textures".to_string(), value: textures_property("unsigned"), signature: None };
        let own = session.player_entity().base().uuid();
        for uuid in [own, Uuid::from_u128(2)] {
            let entry = PlayerListEntry { properties: vec![property.clone()], ..entry(uuid, false) };
            update(&session, PlayerListEntryAction::ADD_PLAYER, entry);
        }
        assert!(session.player_entity().textures().unwrap().skin.is_some());
        let other = session.entity_cache().read().get_player(&Uuid::from_u128(2)).unwrap();
        assert!(other.textures().is_none());
    }

    #[tokio::test]
    async fn the_own_player_stays_out_of_the_list() {
        let session = GeyserSession::for_test().await;
        let own = session.player_entity().base().uuid();
        for listed in [true, false] {
            assert!(update(&session, PlayerListEntryAction::UPDATE_LISTED, entry(own, listed)).is_empty());
        }
    }

    #[tokio::test]
    async fn unknown_players_are_ignored() {
        let session = GeyserSession::for_test().await;
        let entry = entry(Uuid::from_u128(3), true);
        assert!(update(&session, PlayerListEntryAction::UPDATE_LISTED, entry).is_empty());
    }
}
