//! Ported from: the Java test org/geysermc/geyser/scoreboard/network/playerlist/BasicPlayerlistScoreboardTests.java

use super::*;

#[tokio::test]
async fn display() {
    let t = Test::new().await;
    t.objective(Add, "objective", &text("objective"), None);
    t.expect_none();
    t.display(PlayerList, "objective");
    t.expect(show("list", "0", "objective", 1));
}

#[tokio::test]
async fn display_name_colors() {
    let t = Test::new().await;
    t.objective(Add, "objective", r#"{"text":"objective","color":"aqua","bold":true}"#, None);
    t.expect_none();
    t.display(PlayerList, "objective");
    t.expect(show("list", "0", "§b§lobjective", 1));
}

#[tokio::test]
async fn override_with_one_score() {
    let t = Test::new().await;
    t.objective(Add, "objective1", &text("objective1"), None);
    t.objective(Add, "objective2", &text("objective2"), None);
    t.score("Tim203", "objective1", 1);
    t.score("Tim203", "objective2", 2);
    t.expect_none();
    t.display(PlayerList, "objective2");
    t.expect(show("list", "0", "objective2", 1));
    t.expect(players("0", &[(1, 2, SELF)]));
    t.expect_none();
    t.display(PlayerList, "objective1");
    t.expect(hide("0"));
    t.expect(show("list", "2", "objective1", 1));
    t.expect(players("2", &[(3, 1, SELF)]));
}

#[tokio::test]
async fn remove_score() {
    let t = Test::new().await;
    t.objective(Add, "objective1", &text("objective1"), None);
    t.spawn_player_silently("player1", 2);
    t.score("player1", "objective1", 1);
    t.expect_none();
    t.display(PlayerList, "objective1");
    t.expect(show("list", "0", "objective1", 1));
    t.expect(players("0", &[(1, 1, 2)]));
    t.expect_none();
    t.reset("player1", "objective1");
    t.expect(remove("0", &[1]));
    t.expect_none();
    // There used to be a bug where the score was marked as removed (as can be seen in the lines above),
    // but was not actually properly removed and thus resend as deleted on each update.
    // This bit tests that specifically
    t.score("Tim203", "objective1", 2);
    t.expect(players("0", &[(2, 2, SELF)]));
    t.expect_none();
}

#[tokio::test]
async fn remove_player_should_remove_score() {
    let t = Test::new().await;
    t.objective(Add, "objective1", &text("objective1"), None);
    t.score("Tim203", "objective1", 1);
    t.score("player1", "objective1", 2);
    t.expect_none();
    t.display(PlayerList, "objective1");
    t.expect(show("list", "0", "objective1", 1));
    t.expect(players("0", &[(1, 1, SELF)]));
    t.expect_none();
    t.spawn_player_silently("player1", 2);
    // currently the player spawn itself is not a trigger to update the scoreboard
    t.expect_none();
    t.update_scoreboard();
    t.expect(players("0", &[(2, 2, 2)]));
    t.unlist_player(2);
    // currently the removal of a player itself is not a trigger to update the scoreboard
    t.expect_none();
    t.update_scoreboard();
    t.expect(remove("0", &[2]));
}
