//! Ported from: the Java tests BasicSidebarScoreboardTests, VanillaSidebarScoreboardTests,
//! SidebarTeamColorTests and ScoreboardIssueTests

use super::*;

#[tokio::test]
async fn display_and_remove() {
    let t = Test::new().await;
    t.objective(Add, "objective", &text("objective"), None);
    t.expect_none();
    t.display(Sidebar, "objective");
    t.expect(show("sidebar", "0", "objective", 1));
    t.display(Sidebar, "");
    t.expect(hide("0"));
}

#[tokio::test]
async fn display_name_colors() {
    let t = Test::new().await;
    t.objective(Add, "objective", r#"{"text":"objective","color":"aqua","bold":true}"#, None);
    t.expect_none();
    t.display(Sidebar, "objective");
    t.expect(show("sidebar", "0", "§b§lobjective", 1));
}

#[tokio::test]
async fn number_format_fixed() {
    let t = Test::new().await;
    t.objective(
        Add,
        "objective",
        r#"{"text":"objective","color":"aqua","bold":true}"#,
        Some(Fixed(colored("format", "aqua"))),
    );
    t.expect_none();
    t.display(Sidebar, "objective");
    t.expect(show("sidebar", "0", "§b§lobjective", 1));
    t.score("Tim203", "objective", 3);
    t.expect(set("0", &[(1, 3, "Tim203 §r§bformat")]));
}

#[tokio::test]
async fn override_objective() {
    let t = Test::new().await;
    t.objective(Add, "objective1", &text("objective1"), None);
    t.objective(Add, "objective2", &text("objective2"), None);
    t.score("Tim203", "objective1", 1);
    t.score("Tim203", "objective2", 2);
    t.expect_none();
    t.display(Sidebar, "objective2");
    t.expect(show("sidebar", "0", "objective2", 1));
    t.expect(set("0", &[(1, 2, "Tim203")]));
    t.expect_none();
    t.display(Sidebar, "objective1");
    t.expect(hide("0"));
    t.expect(show("sidebar", "2", "objective1", 1));
    t.expect(set("2", &[(3, 1, "Tim203")]));
}

#[tokio::test]
async fn score_should_update_when_team_changes() {
    let t = Test::new().await;
    t.objective(Add, "objective", &text("objective"), None);
    t.score("team-player", "objective", 1);
    t.expect_none();
    t.display(Sidebar, "objective");
    t.expect(show("sidebar", "0", "objective", 1));
    t.expect(set("0", &[(1, 1, "team-player")]));
    t.expect_none();
    t.team("team", EMPTY, EMPTY, Never, None, &["team-player"]);
    t.expect(remove("0", &[1]));
    t.expect(set("0", &[(1, 1, "§rteam-player§r")]));
    t.expect_none();
    t.update_team("team", EMPTY, EMPTY, Never, Some(Black));
    t.expect(remove("0", &[1]));
    t.expect(set("0", &[(1, 1, "§0§r§0team-player§r§0")]));
    t.expect_none();
    t.update_team("team", &text("hi"), EMPTY, Never, Some(Black));
    t.expect(remove("0", &[1]));
    t.expect(set("0", &[(1, 1, "§0hi§r§0team-player§r§0")]));
    t.expect_none();
}

#[tokio::test]
async fn update_scores_when_objective_number_format_changes() {
    let t = Test::new().await;
    t.spawn_player_silently("player1", 2);
    t.objective(Add, "objective1", &text("objective1"), None);
    t.score("player1", "objective1", 1);
    t.expect_none();
    t.display(Sidebar, "objective1");
    t.expect(show("sidebar", "0", "objective1", 1));
    t.expect(set("0", &[(1, 1, "player1")]));
    t.expect_none();
    t.score_with("player2", "objective1", 2, None, Some(Fixed(text("abc"))));
    t.expect(set("0", &[(2, 2, "player2 §rabc")]));
    t.spawn_player_silently("player2", 3);
    // First check just updating the number format
    t.objective(Update, "objective1", &text("objective1"), Some(Fixed(text("hi"))));
    t.expect(remove("0", &[1]));
    t.expect(set("0", &[(1, 1, "player1 §rhi")]));
    t.expect_none();
    // Ensure state is cleanly reset for the propagated number format score, by updating a score that has its own number format
    t.score_with("player2", "objective1", 3, None, Some(Fixed(text("abc"))));
    t.expect(set("0", &[(2, 3, "player2 §rabc")]));
    t.expect_none();
    // But also check updating both the objective name and format
    t.objective(Update, "objective1", &text("obj"), Some(Fixed(text("hello"))));
    t.expect(hide("0"));
    t.expect(show("sidebar", "0", "obj", 1));
    t.expect(set("0", &[(2, 3, "player2 §rabc"), (1, 1, "player1 §rhello")]));
    t.expect_none();
    // Ensure state is cleanly reset for the propagated number format score, by updating a score that has its own number format
    t.score_with("player2", "objective1", 4, None, Some(Fixed(text("abc"))));
    t.expect(set("0", &[(2, 4, "player2 §rabc")]));
    t.expect_none();
}

#[tokio::test]
async fn display_and_add_score() {
    let t = Test::new().await;
    t.objective(Add, "objective", &text("objective"), None);
    t.expect_none();
    t.display(Sidebar, "objective");
    t.expect(show("sidebar", "0", "objective", 1));
    t.expect_none();
    t.score("owner", "objective", 1);
    t.expect(set("0", &[(1, 1, "owner")]));
}

#[tokio::test]
async fn display_and_change_score_value() {
    let t = Test::new().await;
    t.objective(Add, "objective", &text("objective"), None);
    t.score("owner", "objective", 1);
    t.expect_none();
    t.display(Sidebar, "objective");
    t.expect(show("sidebar", "0", "objective", 1));
    t.expect(set("0", &[(1, 1, "owner")]));
    t.expect_none();
    t.score("owner", "objective", 2);
    t.expect(set("0", &[(1, 2, "owner")]));
}

// The next two make sure that MCPE-143063 is handled: a line keeps its name until it's removed

#[tokio::test]
async fn display_and_change_score_display_name() {
    let t = Test::new().await;
    t.objective(Add, "objective", &text("objective"), None);
    t.score("owner", "objective", 1);
    t.expect_none();
    t.display(Sidebar, "objective");
    t.expect(show("sidebar", "0", "objective", 1));
    t.expect(set("0", &[(1, 1, "owner")]));
    t.expect_none();
    t.score_with("owner", "objective", 1, Some(&text("hi")), None);
    t.expect(remove("0", &[1]));
    t.expect(set("0", &[(1, 1, "hi")]));
}

#[tokio::test]
async fn display_and_change_score_display_name_and_value() {
    let t = Test::new().await;
    t.objective(Add, "objective", &text("objective"), None);
    t.score("owner", "objective", 1);
    t.expect_none();
    t.display(Sidebar, "objective");
    t.expect(show("sidebar", "0", "objective", 1));
    t.expect(set("0", &[(1, 1, "owner")]));
    t.expect_none();
    t.score_with("owner", "objective", 2, Some(&text("hi")), None);
    t.expect(remove("0", &[1]));
    t.expect(set("0", &[(1, 2, "hi")]));
}

#[tokio::test]
async fn sidebar_color_detection_issue() {
    let t = Test::new().await;
    t.team("team", EMPTY, EMPTY, Never, None, &["Tim203"]);
    t.objective(Add, "objective1", &text("objective"), None);
    t.display(BelowName, "objective1");
    t.objective(Add, "objective2", &text("objective"), None);
    t.expect_none();
    t.display(Sidebar, "objective2");
    t.expect(show("sidebar", "1", "objective", 1));
}

#[tokio::test]
async fn sidebar_color_switch_state_should_reset() {
    let t = Test::new().await;
    t.team("team", EMPTY, EMPTY, Never, Some(Green), &["Tim203"]);
    // Create the first sidebar team, should work just fine.
    t.objective(Add, "green", &text("green"), None);
    t.score("abc", "green", 1);
    t.display(SidebarTeamGreen, "green");
    t.expect(show("sidebar", "0", "green", 1));
    t.expect(set("0", &[(1, 1, "abc")]));
    t.expect_none();
    t.objective(Add, "blue", &text("blue"), None);
    t.score("abc", "blue", 2);
    t.display(SidebarTeamBlue, "blue");
    t.expect_none();
    // Update the team color the user is in to point it to another sidebar.
    // The old objective should be removed as sidebar and the sidebar with the new color should be displayed cleanly.
    t.update_team("team", EMPTY, EMPTY, Never, Some(Blue));
    t.expect(hide("0"));
    t.expect(show("sidebar", "2", "blue", 1));
    t.expect(set("2", &[(3, 2, "abc")]));
    t.expect_none();
    // Here's what we have to gate, when the user switches back to the old color objective that's been displayed before,
    // the state of that objective needs to be reset too. It's no longer an UPDATE, but an ADD for the user.
    t.update_team("team", EMPTY, EMPTY, Never, Some(Green));
    t.expect(hide("2"));
    t.expect(show("sidebar", "0", "green", 1));
    t.expect(set("0", &[(1, 1, "abc")]));
    t.expect_none();
    // While we're at it, lets also do the cases of switching from- and to the generic sidebar slot.
    t.objective(Add, "generic", &text("generic"), None);
    t.score("abc", "generic", 3);
    t.display(Sidebar, "generic");
    t.expect_none();
    t.update_team("team", EMPTY, EMPTY, Never, None);
    t.expect(hide("0"));
    t.expect(show("sidebar", "4", "generic", 1));
    t.expect(set("4", &[(5, 3, "abc")]));
    t.expect_none();
    t.update_team("team", EMPTY, EMPTY, Never, Some(Blue));
    t.expect(hide("4"));
    t.expect(show("sidebar", "2", "blue", 1));
    t.expect(set("2", &[(3, 2, "abc")]));
    t.expect_none();
    // While we're at it, also do the cases of switching from- and to a team that has a color but no specific sidebar for it.
    t.update_team("team", EMPTY, EMPTY, Never, Some(Red));
    t.expect(hide("2"));
    t.expect(show("sidebar", "4", "generic", 1));
    t.expect(set("4", &[(5, 3, "abc")]));
    t.expect_none();
    t.update_team("team", EMPTY, EMPTY, Never, Some(Green));
    t.expect(hide("4"));
    t.expect(show("sidebar", "0", "green", 1));
    t.expect(set("0", &[(1, 1, "abc")]));
    t.expect_none();
}

#[tokio::test]
async fn reset_then_readd_same_line() {
    let t = Test::new().await;
    t.objective(Add, "objective", &text("objective"), None);
    t.display(Sidebar, "objective");
    t.expect(show("sidebar", "0", "objective", 1));
    t.score("line1", "objective", 1);
    t.expect(set("0", &[(1, 1, "line1")]));
    t.expect_none();
    // the plugin clears its board
    t.reset("line1", "objective");
    t.expect(remove("0", &[1]));
    t.expect_none();
    // and re-adds the identical line, which must be sent to Bedrock again
    t.score("line1", "objective", 1);
    t.expect(set("0", &[(2, 1, "line1")]));
    t.expect_none();
}
