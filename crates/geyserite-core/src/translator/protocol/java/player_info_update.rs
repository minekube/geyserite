//! Keeps the player list up to date
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaPlayerInfoUpdateTranslator.java

use std::sync::Arc;

use geyserite_protocol_java::packets::clientbound::{
    ClientboundPlayerInfoUpdatePacket, PlayerListEntry,
};

use crate::entity::PlayerEntity;
use crate::session::GeyserSession;
use crate::skin::manager::build_entry_from_cached_skin;
use crate::skin::{Avatar, Textures};
use crate::translator::PacketTranslator;
use crate::util::player_list_utils::{
    batch_send_player_list_add, batch_send_player_list_remove, should_limit_player_list_entries,
};

pub struct JavaPlayerInfoUpdateTranslator;

impl PacketTranslator<ClientboundPlayerInfoUpdatePacket> for JavaPlayerInfoUpdateTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundPlayerInfoUpdatePacket) {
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
            player.base().set_nametag(name.clone());
        }
        player.set_skin(session, textures(entry, |value, _| Textures::parse(value)));
        return;
    }
    let textures = textures(entry, Textures::parse_signed).map(Arc::new);
    let geyser_id = session.entity_cache().read().next_entity_id();
    let player = Arc::new(PlayerEntity::new(geyser_id, uuid, entry.name.clone(), textures));
    let added = session.entity_cache().write().add_player_entity(player.clone());
    if added {
        session.scoreboard().player_registered(session, &player);
    }
}

fn update_listed(session: &GeyserSession, entries: &[PlayerListEntry]) {
    let mut to_add = Vec::new();
    let mut to_remove = Vec::new();
    let limited = should_limit_player_list_entries(session);
    for entry in entries {
        let uuid = entry.profile_id;
        if uuid == session.player_entity().base().uuid() {
            let player = session.player_entity();
            if entry.listed && !limited {
                to_add.push(build_entry_from_cached_skin(session, &Avatar::own(session)));
            } else if !entry.listed && player.is_listed() {
                to_remove.push(session.tab_list_uuid());
            }
            player.set_listed(entry.listed);
            continue;
        }

        let player = session.entity_cache().read().get_player_entity(&uuid);
        let Some(player) = player else {
            tracing::debug!(
                "Ignoring player info update for unknown player: {}",
                crate::privacy::runtime_detail(&uuid)
            );
            continue;
        };
        if entry.listed && !limited {
            to_add.push(build_entry_from_cached_skin(session, &Avatar::player(&player)));
            session.waypoint_list_player(&player);
        } else if !entry.listed && player.is_listed() {
            to_remove.push(player.tab_list_uuid());
            session.waypoint_unlist_player(&player);
        }
        player.set_listed(entry.listed);
    }

    if !to_add.is_empty() {
        batch_send_player_list_add(session, to_add);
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
    use crate::skin::web::testing::textures_property;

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
        let player = session.entity_cache().read().get_player_entity(&uuid).unwrap();
        assert_eq!(added[0].entity_id, player.geyser_id() as i64);

        // Hidden from the list, for example by a vanish plugin
        let sent = update(&session, PlayerListEntryAction::UPDATE_LISTED, entry(uuid, false));
        assert!(matches!(sent.as_slice(), [PlayerListAction::Remove(removed)] if removed == &[uuid]));
        assert!(!player.is_listed());
        assert!(update(&session, PlayerListEntryAction::UPDATE_LISTED, entry(uuid, false)).is_empty());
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
                action => panic!("{action:?}"),
            })
            .collect();
        assert_eq!(added.iter().map(Vec::len).collect::<Vec<_>>(), [16, 16, 8]);
        for (sent, entry) in added.concat().iter().zip(&entries) {
            assert_eq!((sent.uuid, Some(&sent.name)), (entry.profile_id, entry.name.as_ref()));
            let looks = crate::skin::provider::determine_fallback_skin_data(entry.profile_id);
            assert_eq!((&sent.skin.skin_data[..], &*sent.skin.skin_id), (looks.skin.skin_data(), looks.skin.texture_url()));
            assert_eq!(sent.skin.skin_resource_patch, *looks.geometry.geometry_name);
            assert!(sent.skin.geometry_data.contains("geometry.humanoid"));
            assert!(sent.trusted_skin && sent.skin.trusted && sent.skin.override_arm_size);
        }
    }

    #[tokio::test]
    async fn only_the_own_skin_needs_no_signature() {
        let session = GeyserSession::for_test().await;
        let property = GameProfileProperty {
            name: "textures".to_string(),
            value: textures_property("unsigned"),
            signature: None,
        };
        let own = session.player_entity().base().uuid();
        for uuid in [own, Uuid::from_u128(2)] {
            let entry = PlayerListEntry { properties: vec![property.clone()], ..entry(uuid, false) };
            update(&session, PlayerListEntryAction::ADD_PLAYER, entry);
        }
        assert!(session.player_entity().textures().unwrap().skin.is_some());
        let other = session.entity_cache().read().get_player_entity(&Uuid::from_u128(2)).unwrap();
        assert!(other.textures().is_none());
    }

    #[tokio::test]
    async fn unknown_players_are_ignored() {
        let session = GeyserSession::for_test().await;
        let entry = entry(Uuid::from_u128(3), true);
        assert!(update(&session, PlayerListEntryAction::UPDATE_LISTED, entry).is_empty());
    }
}
