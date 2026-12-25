//! Ported from: the Java test org/geysermc/geyser/scoreboard/network/sidebar/OrderAndLimitSidebarScoreboardTests.java

use super::*;

#[tokio::test]
async fn above_display_limit() {
    let t = Test::new().await;
    t.objective(Add, "objective", &text("objective"), None);
    // some are in an odd order to make sure that there is no bias for which score is send first,
    // and to make sure that the score value also doesn't influence the order
    t.score("a", "objective", 1);
    t.score("b", "objective", 2);
    t.score("c", "objective", 3);
    t.score("d", "objective", 5);
    t.score("e", "objective", 4);
    t.score("f", "objective", 6);
    t.score("g", "objective", 9);
    t.score("h", "objective", 8);
    t.score("i", "objective", 7);
    t.score("p", "objective", 10);
    t.score("o", "objective", 11);
    t.score("n", "objective", 12);
    t.score("m", "objective", 13);
    t.score("k", "objective", 14);
    t.score("l", "objective", 15);
    t.score("j", "objective", 16);
    t.score("q", "objective", 17);
    t.expect_none();
    t.display(Sidebar, "objective");
    t.expect(show("sidebar", "0", "objective", 1));
    t.expect(set(
        "0",
        &[
            (1, 17, "q"),
            (2, 16, "j"),
            (3, 15, "l"),
            (4, 14, "k"),
            (5, 13, "m"),
            (6, 12, "n"),
            (7, 11, "o"),
            (8, 10, "p"),
            (9, 9, "g"),
            (10, 8, "h"),
            (11, 7, "i"),
            (12, 6, "f"),
            (13, 5, "d"),
            (14, 4, "e"),
            (15, 3, "c"),
        ],
    ));
    t.expect_none();
    // remove a score
    t.reset("m", "objective");
    t.expect(remove("0", &[5]));
    t.expect(set("0", &[(16, 2, "b")]));
    // add a score
    t.score("aa", "objective", 13);
    t.expect(remove("0", &[16]));
    t.expect(set("0", &[(17, 13, "aa")]));
    // add score with same score value (after)
    t.score("ga", "objective", 9);
    t.expect(remove("0", &[15, 9]));
    t.expect(set("0", &[(9, 9, "§0§rg"), (18, 9, "§1§rga")]));
    // add another score with same score value (before all)
    t.score("ag", "objective", 9);
    t.expect(remove("0", &[14, 9, 18]));
    t.expect(set("0", &[(19, 9, "§0§rag"), (9, 9, "§1§rg"), (18, 9, "§2§rga")]));
    // remove score with same value
    t.reset("g", "objective");
    t.expect(remove("0", &[9, 18]));
    t.expect(set("0", &[(18, 9, "§1§rga"), (20, 4, "e")]));
    // remove the other score with the same value
    t.reset("ga", "objective");
    t.expect(remove("0", &[18, 19]));
    t.expect(set("0", &[(19, 9, "ag"), (21, 3, "c")]));
}

#[tokio::test]
async fn above_display_limit_with_team() {
    let t = Test::new().await;
    t.objective(Add, "objective", &text("objective"), None);
    // some are in an odd order to make sure that there is no bias for which score is send first,
    // and to make sure that the score value also doesn't influence the order
    t.score("a", "objective", 1);
    t.score("b", "objective", 2);
    t.score("c", "objective", 3);
    t.score("d", "objective", 5);
    t.score("e", "objective", 4);
    t.score("f", "objective", 6);
    t.score("g", "objective", 9);
    t.score("h", "objective", 8);
    t.score("i", "objective", 7);
    t.score("p", "objective", 10);
    t.score("o", "objective", 11);
    t.score("n", "objective", 12);
    t.score("m", "objective", 13);
    t.score("k", "objective", 14);
    t.score("l", "objective", 15);
    t.score("j", "objective", 16);
    t.score("q", "objective", 17);
    t.team("team1", &text("prefix"), &text("suffix"), Always, Some(DarkRed), &["f", "o"]);
    t.expect_none();
    t.display(Sidebar, "objective");
    t.expect(show("sidebar", "0", "objective", 1));
    t.expect(set(
        "0",
        &[
            (1, 17, "q"),
            (2, 16, "j"),
            (3, 15, "l"),
            (4, 14, "k"),
            (5, 13, "m"),
            (6, 12, "n"),
            (7, 11, "§4prefix§r§4o§r§4suffix"),
            (8, 10, "p"),
            (9, 9, "g"),
            (10, 8, "h"),
            (11, 7, "i"),
            (12, 6, "§4prefix§r§4f§r§4suffix"),
            (13, 5, "d"),
            (14, 4, "e"),
            (15, 3, "c"),
        ],
    ));
    t.expect_none();
    // remove a score
    t.reset("m", "objective");
    t.expect(remove("0", &[5]));
    t.expect(set("0", &[(16, 2, "b")]));
    // add a score
    t.score("aa", "objective", 13);
    t.expect(remove("0", &[16]));
    t.expect(set("0", &[(17, 13, "aa")]));
    // add some teams for the upcoming score adds
    t.team("team2", &text("prefix"), &text("suffix"), Always, Some(DarkAqua), &["oa"]);
    t.team("team3", &text("prefix"), &text("suffix"), Always, Some(DarkPurple), &["ao"]);
    t.expect_none();
    // add a score that on Java should be after 'o', but would be before on Bedrock without manual order
    // due to the team color
    t.score("oa", "objective", 11);
    t.expect(remove("0", &[15, 7]));
    t.expect(set("0", &[(7, 11, "§0§r§4prefix§r§4o§r§4suffix"), (18, 11, "§1§r§3prefix§r§3oa§r§3suffix")]));
    // add a score that on Java should be before 'o', but would be after on Bedrock without manual order
    // due to the team color
    t.score("ao", "objective", 11);
    t.expect(remove("0", &[14, 7, 18]));
    t.expect(set(
        "0",
        &[
            (19, 11, "§0§r§5prefix§r§5ao§r§5suffix"),
            (7, 11, "§1§r§4prefix§r§4o§r§4suffix"),
            (18, 11, "§2§r§3prefix§r§3oa§r§3suffix"),
        ],
    ));
    // remove original 'o' score
    t.reset("o", "objective");
    t.expect(remove("0", &[7, 18]));
    t.expect(set("0", &[(18, 11, "§1§r§3prefix§r§3oa§r§3suffix"), (20, 4, "e")]));
    // remove the other score with the same value as 'o'
    t.reset("oa", "objective");
    t.expect(remove("0", &[18, 19]));
    t.expect(set("0", &[(19, 11, "§5prefix§r§5ao§r§5suffix"), (21, 3, "c")]));
}
