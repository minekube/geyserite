//! When the scoreboard is sent, and packets that Java ignores.

use super::*;

#[tokio::test]
async fn packets_above_the_threshold_leave_the_update_to_the_updater() {
    let session = GeyserSession::for_test().await;
    let packets = session.world_cache().scoreboard_session();
    let sending = (0..30).take_while(|_| packets.count_packet()).count();
    // `advanced.scoreboard-packet-threshold` is 20, and the 20th packet reaches it
    assert_eq!(sending, 19);

    // The rate of the last second still counts in the next one
    assert!(!packets.reset_packets_per_second(20));
    assert!(!packets.count_packet());
    // A calm second later, the packets send it again
    assert!(packets.reset_packets_per_second(20));
    assert!(packets.count_packet());
}

#[tokio::test]
async fn packets_for_missing_objectives_and_teams_are_ignored() {
    let t = Test::new().await;
    t.objective(Update, "missing", &text("missing"), None);
    t.remove_objective("missing");
    t.display(Sidebar, "missing");
    t.score("player", "missing", 1);
    t.reset("player", "missing");
    t.update_team("missing", EMPTY, EMPTY, Always, None);
    t.join("missing", &["player"]);
    t.leave("missing", &["player"]);
    t.remove_team("missing");
    t.expect_none();
}

#[tokio::test]
async fn an_objective_or_team_cannot_be_added_twice() {
    let t = Test::new().await;
    t.objective(Add, "objective", &text("first"), None);
    t.objective(Add, "objective", &text("second"), None);
    t.display(Sidebar, "objective");
    t.expect(show("sidebar", "0", "first", 1));

    t.team("team", &text("first"), EMPTY, Always, None, &["line"]);
    t.team("team", &text("second"), EMPTY, Always, None, &["line"]);
    t.score("line", "objective", 1);
    t.expect(set("0", &[(1, 1, "first§rline§r")]));
}

#[tokio::test]
async fn a_displayed_objective_is_removed_and_registered_again() {
    let t = Test::new().await;
    t.objective(Add, "objective", &text("old"), None);
    t.score("line", "objective", 1);
    t.display(Sidebar, "objective");
    t.expect(show("sidebar", "0", "old", 1));
    t.expect(set("0", &[(1, 1, "line")]));

    t.remove_objective("objective");
    t.expect(hide("0"));

    t.objective(Add, "objective", &text("new"), None);
    t.expect_none();
    t.display(Sidebar, "objective");
    t.expect(show("sidebar", "2", "new", 1));
}

/// The client is told that the first one is gone, like when another objective takes the slot
#[tokio::test]
async fn an_objective_has_a_slot_only_once() {
    let t = Test::new().await;
    t.objective(Add, "a", &text("a"), None);
    t.objective(Add, "b", &text("b"), None);
    t.display(Sidebar, "a");
    t.expect(show("sidebar", "0", "a", 1));
    t.display(Sidebar, "a");
    t.expect(hide("0"));
    t.expect(show("sidebar", "1", "a", 1));
    for _ in 0..100 {
        t.display(Sidebar, "b");
        t.display(Sidebar, "a");
    }
    while t.next_packet().is_some() {}
    let slots = |name| t.session.scoreboard().objective(name).unwrap().active_slots().len();
    assert_eq!([slots("a"), slots("b")], [1, 0]);
}

#[cfg(unix)]
#[tokio::test]
async fn many_names_leave_a_large_team_quickly() {
    let t = Test::new().await;
    for id in 2..702 {
        t.spawn_player_silently(&format!("player{id}"), id);
    }
    let names: Vec<_> = (2..30_000).map(|id| format!("player{id}")).collect();
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    t.team("old", EMPTY, EMPTY, Always, None, &names);
    t.team("new", EMPTY, EMPTY, Always, None, &[]);
    let before = crate::test_time::thread_time();
    t.join("new", &names[700..]);
    let time = crate::test_time::thread_time().saturating_sub(before);
    assert!(time.as_secs() < 3, "{time:?}");
    while t.next_packet().is_some() {}
}

#[tokio::test]
async fn all_scores_of_a_player_can_be_reset() {
    let t = Test::new().await;
    t.objective(Add, "sidebar", &text("sidebar"), None);
    t.objective(Add, "list", &text("list"), None);
    t.score("Tim203", "sidebar", 1);
    t.score("Tim203", "list", 2);
    t.display(Sidebar, "sidebar");
    t.expect(show("sidebar", "0", "sidebar", 1));
    t.expect(set("0", &[(1, 1, "Tim203")]));
    t.display(PlayerList, "list");
    t.expect(show("list", "2", "list", 1));
    t.expect(players("2", &[(3, 2, SELF)]));

    t.reset_score("Tim203", None);
    t.expect(Sent::Remove(vec![(3, "2".to_string()), (1, "0".to_string())]));
}

#[tokio::test]
async fn lines_that_start_with_a_hash_are_hidden() {
    let t = Test::new().await;
    t.objective(Add, "sidebar", &text("sidebar"), None);
    t.display(Sidebar, "sidebar");
    t.expect(show("sidebar", "0", "sidebar", 1));
    t.score("#hidden", "sidebar", 1);
    t.expect_none();
    t.score("shown", "sidebar", 1);
    t.expect(set("0", &[(1, 1, "shown")]));
}
