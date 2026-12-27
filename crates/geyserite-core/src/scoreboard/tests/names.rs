//! Ported from: the Java tests NameVisibilityScoreboardTest and
//! NametagScoreboardTests

use bedrock_protocol_rs::packet::SetEntityLinkPacket;

use super::*;
use crate::translator::text_budget::growing_text;

/// They are kept for every entity and every line
#[tokio::test]
async fn names_cannot_become_long() {
    const LIMIT: usize = 5000;
    let t = Test::new().await;
    let long = growing_text(3).to_string();
    t.spawn_player_silently("player1", 2);
    let name = || match t.next_packet() {
        Some(Sent::Data(2, data)) => match data.get(&NAME).or(data.get(&SCORE)) {
            Some(EntityDataValue::String(text)) => text.len(),
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    };
    let is_limited = |length: usize| assert!((1000..LIMIT).contains(&length), "{length}");
    t.team("team", &long, &long, Always, None, &["player1"]);
    is_limited(name());
    t.update_team("team", &long, &long, Always, Some(Red));
    is_limited(name());

    t.objective(Add, "objective", &long, Some(Fixed(long.clone())));
    t.display(BelowName, "objective");
    let below_name = name();
    assert!((1000..2 * LIMIT).contains(&below_name), "{below_name}");
    t.display(BelowName, "");
    while t.next_packet().is_some() {}

    t.score_with("owner", "objective", 1, Some(&long), Some(NumberFormat::Blank));
    t.score_with("owner", "objective", 2, Some(&long), Some(NumberFormat::Blank));
    t.display(Sidebar, "objective");
    assert!(matches!(t.next_packet(), Some(Sent::Show { name, .. }) if name.len() < LIMIT));
    let Some(Sent::Lines(lines)) = t.next_packet() else { panic!("no lines") };
    is_limited(lines[0].3.len());
}

#[tokio::test]
async fn player_visibility_never() {
    let t = Test::new().await;
    t.spawn_player_silently("player1", 2);
    t.team("team1", &text("prefix"), &text("suffix"), Never, Some(DarkRed), &["player1"]);
    t.expect(data(2, &[(NAME, string(""))]));
}

#[tokio::test]
async fn player_visibility_hide_for_other_team() {
    let t = Test::new().await;
    t.spawn_player_silently("player1", 2);
    t.team("team1", &text("prefix"), &text("suffix"), HideForOtherTeams, Some(DarkRed), &["player1"]);
    // only hidden if session player (Tim203) is in a team as well
    t.expect(data(2, &[(NAME, string("§4prefix§r§4player1§r§4suffix"))]));
    t.expect_none();
    // create another team and add Tim203 to it
    t.team("team2", &text("prefix"), &text("suffix"), Never, Some(DarkRed), &["Tim203"]);
    // Tim203 is now in another team, so it should be hidden
    t.expect(data(2, &[(NAME, string(""))]));
    t.expect_none();
    // add Tim203 to same team as player1, score should be visible again
    t.join("team1", &["Tim203"]);
    t.expect(data(2, &[(NAME, string("§4prefix§r§4player1§r§4suffix"))]));
}

#[tokio::test]
async fn player_visibility_hide_for_own_team() {
    let t = Test::new().await;
    t.spawn_player_silently("player1", 2);
    t.team("team1", &text("prefix"), &text("suffix"), HideForOwnTeam, Some(DarkRed), &["player1"]);
    // Tim203 is not in a team (let alone the same team), so should be visible
    t.expect(data(2, &[(NAME, string("§4prefix§r§4player1§r§4suffix"))]));
    t.expect_none();
    // Tim203 is now in the same team as player1, so should be hidden
    t.join("team1", &["Tim203"]);
    t.expect(data(2, &[(NAME, string(""))]));
    t.expect_none();
    // create another team and add Tim203 to there, score should be visible again
    t.team("team2", &text("prefix"), &text("suffix"), Never, Some(DarkRed), &["Tim203"]);
    t.expect(data(2, &[(NAME, string("§4prefix§r§4player1§r§4suffix"))]));
}

#[tokio::test]
async fn player_visibility_always() {
    let t = Test::new().await;
    t.spawn_player_silently("player1", 2);
    t.team("team1", &text("prefix"), &text("suffix"), Always, Some(DarkRed), &["player1"]);
    t.expect(data(2, &[(NAME, string("§4prefix§r§4player1§r§4suffix"))]));
    // adding self to another team shouldn't make a difference
    t.team("team2", &text("prefix"), &text("suffix"), Always, Some(DarkRed), &["Tim203"]);
    t.expect_none();
    // adding self to player1 team shouldn't matter
    t.join("team1", &["Tim203"]);
    t.expect_none();
}

#[tokio::test]
async fn teams_dont_override_custom_name() {
    let t = Test::new().await;
    t.spawn_player_silently("Tim203", 2);
    t.spawn_armor_stand(3);
    t.metadata(3, 3, EntityMetadataValue::Boolean(true));
    // We should be showing the generic type now, as no custom name is set
    t.expect(data(
        3,
        &[(NAME, string("entity.minecraft.armor_stand")), (NAMETAG_ALWAYS_SHOW, Byte(1)), (SCALE, Float(1.0))],
    ));
    // Now: Send custom name, it should show up too
    t.custom_name(3, "Custom Name");
    t.expect(data(3, &[(NAME, string("Custom Name")), (SCALE, Float(1.0))]));
    // Adding the session player into a team refreshes all entities
    t.team("team1", &text("prefix"), &text("suffix"), Always, Some(DarkRed), &["Tim203"]);
    t.expect(data(2, &[(NAME, string("§4prefix§r§4Tim203§r§4suffix"))]));
    // Ensure we don't update the armor stand name; it shouldn't be reset
    t.expect_none();
}

#[tokio::test]
async fn any_passengers_hide_player_name() {
    let t = Test::new().await;
    t.spawn_player_silently("eclipseisoffline", 2);
    t.spawn_armor_stand(3);
    t.passengers(2, &[3]);
    t.expect_other::<SetEntityLinkPacket>();
    t.expect_data(3);
    // Like all of these, the name is only sent when something else asks for it
    t.expect_none();
    t.update_metadata(2);
    t.expect(data(2, &[(NAME, string(""))]));
}

#[tokio::test]
async fn team_visibility_overrides_passengers() {
    let t = Test::new().await;
    t.spawn_player_silently("eclipseisoffline", 2);
    t.spawn_armor_stand(3);
    t.team("team1", &text("prefix"), &text("suffix"), Always, Some(DarkRed), &["eclipseisoffline"]);
    t.expect_data(2);
    t.passengers(2, &[3]);
    t.expect_other::<SetEntityLinkPacket>();
    t.expect_data(3);
    // Java checks the team visibility before passengers, so the name stays
    t.update_metadata(2);
    t.expect_none();
}

#[tokio::test]
async fn passengers_dont_hide_armor_stand_name() {
    let t = Test::new().await;
    t.spawn_armor_stand(2);
    t.spawn_armor_stand(3);
    t.custom_name(2, "apples are gud");
    t.expect(data(2, &[(NAME, string("apples are gud")), (SCALE, Float(1.0))]));
    t.passengers(2, &[3]);
    t.expect_other::<SetEntityLinkPacket>();
    t.expect_data(3);
    // Java only checks if the custom name is visible for armor stands, so the name stays
    t.update_metadata(2);
    t.expect_none();
}

#[tokio::test]
async fn armor_stand_vehicle_shows_new_name() {
    let t = Test::new().await;
    t.spawn_armor_stand(2);
    t.spawn_armor_stand(3);
    t.passengers(2, &[3]);
    t.expect_other::<SetEntityLinkPacket>();
    t.expect_data(3);
    t.custom_name(2, "apples are gud");
    // The custom name is sent, even though the armor stand is a vehicle
    t.expect(data(2, &[(NAME, string("apples are gud")), (SCALE, Float(1.0))]));
}

#[tokio::test]
async fn team_add_entity_test_overrides() {
    let t = Test::new().await;
    t.spawn_player_silently("player1", 2);
    t.team("team1", &colored("", "green"), &colored("", "blue"), Always, Some(White), &["player1"]);
    t.expect(data(2, &[(NAME, string("§f§r§fplayer1§r§f"))]));
    t.expect_none();
    // Ensure that the entity is tracking updates on team1
    t.update_team("team1", &colored("hi", "green"), &colored("", "blue"), Always, Some(White));
    t.expect(data(2, &[(NAME, string("§f§ahi§r§fplayer1§r§f"))]));
    t.expect_none();
    t.team("team2", &colored("", "green"), &colored("", "red"), Always, Some(Black), &["player1"]);
    t.expect(data(2, &[(NAME, string("§0§r§0player1§r§0"))]));
    t.expect_none();
    // Ensure that the entity is no longer tracking updates from team1
    t.update_team("team1", &colored("hello", "green"), &colored("", "blue"), Always, Some(White));
    t.expect_none();
    // Ensure that the entity is tracking updates from team2
    t.update_team("team2", &colored("hi", "green"), &colored("", "red"), Always, Some(Black));
    t.expect(data(2, &[(NAME, string("§0§ahi§r§0player1§r§0"))]));
    t.expect_none();
    t.join("team1", &["player1"]);
    t.expect(data(2, &[(NAME, string("§f§ahello§r§fplayer1§r§f"))]));
    t.expect_none();
    // Ensure that the entity is no longer tracking updates from team2
    t.update_team("team2", &colored("hello", "green"), &colored("", "red"), Always, Some(Black));
    t.expect_none();
    // Ensure that the entity is tracking updates from team1
    t.update_team("team1", &colored("hi", "green"), &colored("hi", "blue"), Always, Some(White));
    t.expect(data(2, &[(NAME, string("§f§ahi§r§fplayer1§r§f§9hi"))]));
    t.expect_none();
}
