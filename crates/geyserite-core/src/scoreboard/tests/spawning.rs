//! Names and scores of entities that spawn, leave and come back.

use bedrock_protocol_rs::packet::{RemoveEntityPacket, SoftEnumUpdateType};

use super::*;

/// Ported from: `ScoreboardIssueTests.nameNotUpdating`
#[tokio::test]
async fn npc_and_hologram_of_a_plugin() {
    let t = Test::new().await;
    t.list_player("1297", 1297);
    t.expect_none();
    t.team("npc_team_1297", EMPTY, EMPTY, Never, Some(White), &[]);
    t.join("npc_team_1297", &["1297"]);
    t.spawn_listed_player(1297);
    assert_eq!(t.expect_spawn(1297).0, Some(string("")));
    t.expect_none();

    // The hologram above the npc is a named armor stand
    t.spawn_armor_stand(1298);
    t.custom_name(1298, "tesss");
    // An armor stand sends its size with each name
    t.expect(data(1298, &[(NAME, string("tesss")), (SCALE, Float(1.0))]));
    t.team("npc_team_1298", EMPTY, EMPTY, Never, Some(White), &[]);
    t.join("npc_team_1298", &[&uuid(1298).to_string()]);
    // An armor stand doesn't care about the visibility
    t.expect(data(1298, &[(NAME, string("§f§r§ftesss§r§f"))]));
}

#[tokio::test]
async fn a_team_styles_players_that_spawn_later() {
    let t = Test::new().await;
    t.team("red", &text("[R] "), EMPTY, Always, Some(Red), &["player1"]);
    t.spawn_player("player1", 2);
    assert_eq!(t.expect_spawn(2), (Some(string("§c[R] §r§cplayer1§r§c")), None));

    t.remove_team("red");
    t.expect(data(2, &[(NAME, string("player1"))]));
}

#[tokio::test]
async fn a_player_that_comes_back_has_the_current_name_and_score() {
    let t = Test::new().await;
    t.objective(Add, "health", &text("hp"), None);
    t.score("player1", "health", 20);
    t.display(BelowName, "health");
    t.team("red", EMPTY, EMPTY, Always, Some(Red), &["player1"]);
    t.spawn_player("player1", 2);
    let score = Some(string("20 §rhp"));
    assert_eq!(t.expect_spawn(2), (Some(string("§c§r§cplayer1§r§c")), score.clone()));

    t.remove_entity(2);
    t.expect_other::<RemoveEntityPacket>();
    // Bedrock doesn't know the player now
    t.leave("red", &["player1"]);
    t.expect_none();

    t.spawn_listed_player(2);
    // Its name is only in the packet itself, as nobody changed it since
    assert_eq!(t.expect_spawn(2), (None, score));

    // Hidden, so the text below the name goes with it
    t.team("hidden", EMPTY, EMPTY, Never, None, &["player1"]);
    t.expect(data(2, &[(NAME, string("")), (SCORE, string(""))]));
    t.remove_entity(2);
    t.expect_other::<RemoveEntityPacket>();
    t.spawn_listed_player(2);
    assert_eq!(t.expect_spawn(2), (Some(string("")), Some(string(""))));
}

#[tokio::test]
async fn nothing_is_left_after_the_configuration_starts_again() {
    let t = Test::new().await;
    t.objective(Add, "sidebar", &text("sidebar"), None);
    t.display(Sidebar, "sidebar");
    t.expect(show("sidebar", "0", "sidebar", 1));
    t.team("red", EMPTY, EMPTY, Always, Some(Red), &["player1"]);

    t.session.scoreboard().reset(&t.session);
    t.expect(hide("0"));

    // Nothing is known, so everything can be registered again
    t.display(Sidebar, "sidebar");
    t.expect_none();
    t.objective(Add, "sidebar", &text("sidebar"), None);
    t.display(Sidebar, "sidebar");
    t.expect(show("sidebar", "0", "sidebar", 1));
    t.spawn_player("player1", 2);
    assert_eq!(t.expect_spawn(2).0, None);
}

#[tokio::test]
async fn teams_are_suggested_for_commands() {
    let t = Test::new().await;
    t.team("b", EMPTY, EMPTY, Always, None, &[]);
    t.team("a", EMPTY, EMPTY, Always, None, &[]);
    t.remove_team("b");

    let updates: Vec<_> = t
        .sent()
        .into_iter()
        .map(|mut bytes| {
            assert_eq!(bytes.read_unsigned_var_int().unwrap(), UpdateSoftEnumPacket::PACKET_ID);
            let packet: UpdateSoftEnumPacket = read(&mut bytes);
            assert_eq!(packet.soft_enum.name, "Geyser_Teams");
            let names: Vec<_> = packet.soft_enum.values.into_keys().collect();
            (packet.update_type, names)
        })
        .collect();
    let names = |name: &str| vec![name.to_string()];
    assert_eq!(updates.len(), 3);
    assert!(matches!(&updates[0], (SoftEnumUpdateType::Add, added) if *added == names("b")));
    assert!(matches!(&updates[1], (SoftEnumUpdateType::Add, added) if *added == names("a")));
    assert!(matches!(&updates[2], (SoftEnumUpdateType::Remove, removed) if *removed == names("b")));
    assert_eq!(t.session.scoreboard().team_names(), ["a"]);
}
