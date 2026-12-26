//! Ported from: the Java test org/geysermc/geyser/scoreboard/network/belowname/BasicBelownameScoreboardTests.java

use super::*;

#[tokio::test]
async fn display_with_no_players_and_remove() {
    let t = Test::new().await;
    t.objective(Add, "objective", &text("objective"), None);
    t.display(BelowName, "objective");
    t.display(BelowName, "");
    t.expect_none();
}

#[tokio::test]
async fn display_color_with_one_player() {
    let t = Test::new().await;
    t.spawn_player_silently("player1", 2);
    t.objective(Add, "objective", &colored("objective", "blue"), None);
    t.expect_none();
    t.display(BelowName, "objective");
    t.expect(data(2, &[(SCORE, string("0 §r§9objective"))]));
}

#[tokio::test]
async fn display_with_one_player_and_hide_objective() {
    let t = Test::new().await;
    t.spawn_player_silently("player1", 2);
    t.objective(Add, "objective", &text("objective"), None);
    t.expect_none();
    t.display(BelowName, "objective");
    t.expect(data(2, &[(SCORE, string("0 §robjective"))]));
    t.expect_none();
    t.display(BelowName, "");
    t.expect(data(2, &[(SCORE, string(""))]));
}

#[tokio::test]
async fn number_format_fixed() {
    let t = Test::new().await;
    t.spawn_player_silently("player1", 2);
    t.objective(Add, "objective", &text("objective"), Some(Fixed(colored("yes", "green"))));
    t.expect_none();
    t.display(BelowName, "objective");
    t.expect(data(2, &[(SCORE, string("§ayes §robjective"))]));
    t.expect_none();
    t.display(BelowName, "");
    t.expect(data(2, &[(SCORE, string(""))]));
}

#[tokio::test]
async fn override_objective_and_remove() {
    let t = Test::new().await;
    t.spawn_player_silently("player1", 2);
    t.objective(Add, "objective1", &text("objective1"), None);
    t.objective(Add, "objective2", &text("objective2"), None);
    t.expect_none();
    t.display(BelowName, "objective2");
    t.expect(data(2, &[(SCORE, string("0 §robjective2"))]));
    t.expect_none();
    t.display(BelowName, "objective1");
    t.expect(data(2, &[(SCORE, string(""))]));
    t.expect(data(2, &[(SCORE, string("0 §robjective1"))]));
    t.expect_none();
    t.display(BelowName, "");
    t.expect(data(2, &[(SCORE, string(""))]));
}

#[tokio::test]
async fn only_update_changed_entities() {
    let t = Test::new().await;
    t.spawn_player_silently("player1", 2);
    t.spawn_player_silently("player2", 3);
    t.objective(Add, "objective", &text("objective"), None);
    t.expect_none();
    t.display(BelowName, "objective");
    // Order seems to be unstable, which imo is fine, so we account for that.
    t.expect_unordered(vec![
        data(2, &[(SCORE, string("0 §robjective"))]),
        data(3, &[(SCORE, string("0 §robjective"))]),
    ]);
    t.expect_none();
    // The player's own score is not visible
    t.score("Tim203", "objective", 1);
    t.expect_none();
    t.score("player1", "objective", 1);
    t.expect(data(2, &[(SCORE, string("1 §robjective"))]));
    t.expect_none();
    t.score("player2", "objective", 1);
    t.expect(data(3, &[(SCORE, string("1 §robjective"))]));
    t.expect_none();
    t.reset("player2", "objective");
    t.expect(data(3, &[(SCORE, string("0 §robjective"))]));
    t.expect_none();
    t.reset("Tim203", "objective");
    t.expect_none();
}

#[tokio::test]
async fn update_scores_when_objective_number_format_changes() {
    let t = Test::new().await;
    t.spawn_player_silently("player1", 2);
    t.objective(Add, "objective1", &text("objective1"), None);
    t.score("player1", "objective1", 1);
    t.expect_none();
    t.display(BelowName, "objective1");
    t.expect(data(2, &[(SCORE, string("1 §robjective1"))]));
    t.expect_none();
    t.score_with("player2", "objective1", 1, None, Some(Fixed(text("abc"))));
    t.spawn_player("player2", 3);
    assert_eq!(t.expect_spawn(3).1, Some(string("abc §robjective1")));
    // First check just updating the number format
    t.objective(Update, "objective1", &text("objective1"), Some(Fixed(text("hi"))));
    t.expect(data(2, &[(SCORE, string("hi §robjective1"))]));
    t.expect_none();
    // Ensure state is cleanly reset for the propagated number format score, by updating a score that has its own number format
    let players = t.session.entity_cache().read().all_player_entities();
    for player in players {
        player.forget_below_name_text();
    }
    t.score_with("player2", "objective1", 2, None, Some(Fixed(text("abc"))));
    t.expect(data(3, &[(SCORE, string("abc §robjective1"))]));
    t.expect_none();
    // But also check updating both the objective name and format
    t.objective(Update, "objective1", &text("obj"), Some(Fixed(text("hello"))));
    t.expect_unordered(vec![
        data(3, &[(SCORE, string("abc §robj"))]),
        data(2, &[(SCORE, string("hello §robj"))]),
    ]);
    t.expect_none();
    // Ensure state is cleanly reset for the propagated number format score, by updating a score that has its own number format
    let players = t.session.entity_cache().read().all_player_entities();
    for player in players {
        player.forget_below_name_text();
    }
    t.score_with("player2", "objective1", 3, None, Some(Fixed(text("abc"))));
    t.expect(data(3, &[(SCORE, string("abc §robj"))]));
    t.expect_none();
}

#[tokio::test]
async fn players_get_their_text_when_they_come_near() {
    let t = Test::new().await;
    t.list_player("player1", 2);
    t.objective(Add, "objective", &text("objective"), None);
    t.display(BelowName, "objective");
    t.score("player1", "objective", 5);
    t.expect_none();
    let entity = || t.session.entity_cache().read().get_player_entity(&uuid(2));
    assert!(entity().is_none(), "nobody has seen them");

    t.spawn_listed_player(2);
    assert_eq!(t.expect_spawn(2).1, Some(string("5 §robjective")));
    let spawned = entity().unwrap();
    t.score("player1", "objective", 6);
    t.expect(data(2, &[(SCORE, string("6 §robjective"))]));

    // The same entity comes back, and knows what changed in between
    t.remove_entity(2);
    t.sent();
    t.score("player1", "objective", 7);
    t.spawn_listed_player(2);
    assert_eq!(t.expect_spawn(2).1, Some(string("7 §robjective")));
    assert!(Arc::ptr_eq(&spawned, &entity().unwrap()));
}
