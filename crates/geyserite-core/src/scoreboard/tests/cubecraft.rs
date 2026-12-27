//! Ported from: the Java test org/geysermc/geyser/scoreboard/network/server/CubecraftScoreboardTest.java

use super::*;

#[tokio::test]
async fn scoreboard_of_cubecraft() {
    let t = Test::new().await;
    // unused
    t.team("SB_NoName", EMPTY, EMPTY, Never, None, &[]);
    t.expect_none();
    t.objective(Add, "sidebar", &text("sidebar"), None);
    t.expect_none();
    t.display(Sidebar, "sidebar");
    t.expect(show("sidebar", "0", "sidebar", 1));
    // Now they're going to create a bunch of teams and add players to those teams in a very inefficient way.
    // Presumably this is a leftover from an old system, as these don't seem to do anything but hide their nametags.
    // For which you could just use a single team.
    t.team("2i|1", EMPTY, EMPTY, Always, None, &[]);
    t.update_team("2i|1", EMPTY, EMPTY, Always, Some(DarkGray));
    t.update_team("2i|1", EMPTY, EMPTY, Always, Some(DarkGray));
    t.update_team("2i|1", EMPTY, EMPTY, Always, Some(DarkGray));
    t.update_team("2i|1", EMPTY, EMPTY, Always, Some(DarkGray));
    t.update_team("2i|1", EMPTY, EMPTY, Always, Some(DarkGray));
    t.update_team("2i|1", EMPTY, EMPTY, Never, Some(DarkGray));
    t.update_team("2i|1", EMPTY, EMPTY, Never, Some(DarkGray));
    t.join("2i|1", &["A_Player"]);
    t.team("1y|11", EMPTY, EMPTY, Always, None, &[]);
    t.update_team("1y|11", EMPTY, EMPTY, Always, Some(LightPurple));
    t.update_team("1y|11", EMPTY, EMPTY, Always, Some(LightPurple));
    t.update_team("1y|11", EMPTY, EMPTY, Always, Some(LightPurple));
    t.update_team("1y|11", EMPTY, EMPTY, Always, Some(LightPurple));
    t.update_team("1y|11", EMPTY, EMPTY, Always, Some(LightPurple));
    t.update_team("1y|11", EMPTY, EMPTY, Never, Some(LightPurple));
    t.update_team("1y|11", EMPTY, EMPTY, Never, Some(LightPurple));
    t.join("1y|11", &["B_Player"]);
    t.join("2i|1", &["C_Player"]);
    t.join("2i|1", &["D_Player"]);
    t.join("1y|11", &["E_Player"]);
    t.join("2i|1", &["F_Player"]);
    t.join("2i|1", &["G_Player"]);
    t.team("2e|3", EMPTY, EMPTY, Always, None, &[]);
    t.update_team("2e|3", EMPTY, EMPTY, Always, Some(Blue));
    t.update_team("2e|3", EMPTY, EMPTY, Always, Some(Blue));
    t.update_team("2e|3", EMPTY, EMPTY, Always, Some(Blue));
    t.update_team("2e|3", EMPTY, EMPTY, Always, Some(Blue));
    t.update_team("2e|3", EMPTY, EMPTY, Always, Some(Blue));
    t.update_team("2e|3", EMPTY, EMPTY, Never, Some(Blue));
    t.update_team("2e|3", EMPTY, EMPTY, Never, Some(Blue));
    t.join("2e|3", &["H_Player"]);
    t.join("2i|1", &["I_Player"]);
    t.team("22|9", EMPTY, EMPTY, Always, None, &[]);
    t.update_team("22|9", EMPTY, EMPTY, Always, Some(Aqua));
    t.update_team("22|9", EMPTY, EMPTY, Always, Some(Aqua));
    t.update_team("22|9", EMPTY, EMPTY, Always, Some(Aqua));
    t.update_team("22|9", EMPTY, EMPTY, Always, Some(Aqua));
    t.update_team("22|9", EMPTY, EMPTY, Always, Some(Aqua));
    t.update_team("22|9", EMPTY, EMPTY, Never, Some(Aqua));
    t.update_team("22|9", EMPTY, EMPTY, Never, Some(Aqua));
    t.join("22|9", &["J_Player"]);
    t.join("2i|1", &["K_Player"]);
    t.team("26|7", EMPTY, EMPTY, Always, None, &[]);
    t.update_team("26|7", EMPTY, EMPTY, Always, Some(Aqua));
    t.update_team("26|7", EMPTY, EMPTY, Always, Some(Aqua));
    t.update_team("26|7", EMPTY, EMPTY, Always, Some(Aqua));
    t.update_team("26|7", EMPTY, EMPTY, Always, Some(Aqua));
    t.update_team("26|7", EMPTY, EMPTY, Always, Some(Aqua));
    t.update_team("26|7", EMPTY, EMPTY, Never, Some(Aqua));
    t.update_team("26|7", EMPTY, EMPTY, Never, Some(Aqua));
    t.join("26|7", &["L_Player"]);
    t.join("2e|3", &["M_Player"]);
    t.join("2i|1", &["N_Player"]);
    t.team("1u|13", EMPTY, EMPTY, Always, None, &[]);
    t.update_team("1u|13", EMPTY, EMPTY, Always, Some(LightPurple));
    t.update_team("1u|13", EMPTY, EMPTY, Always, Some(LightPurple));
    t.update_team("1u|13", EMPTY, EMPTY, Always, Some(LightPurple));
    t.update_team("1u|13", EMPTY, EMPTY, Always, Some(LightPurple));
    t.update_team("1u|13", EMPTY, EMPTY, Always, Some(LightPurple));
    t.update_team("1u|13", EMPTY, EMPTY, Never, Some(LightPurple));
    t.update_team("1u|13", EMPTY, EMPTY, Never, Some(LightPurple));
    t.join("1u|13", &["O_Player"]);
    t.join("2i|1", &["P_Player"]);
    t.join("2i|1", &["Q_Player"]);
    t.expect_none();
    // Now that those teams are created and people added to it, they set the final sidebar name and add the lines to it.
    // They're also not doing this efficiently, because they don't add the players when the team is created.
    // Instead, they send an additional packet.
    t.objective(Update, "sidebar", r##"{"text":"","extra":[{"text":"CubeCraft","color":"white","bold":true}]}"##, None);
    t.expect(hide("0"));
    t.expect(show("sidebar", "0", "§f§lCubeCraft", 1));
    t.team("SB_l-0", EMPTY, EMPTY, Always, None, &[]);
    t.join("SB_l-0", &["§0§0"]);
    t.update_team("SB_l-0", r##"{"text":"","extra":[{"text":"","color":"black"}]}"##, EMPTY, Always, None);
    t.expect_none();
    t.score("§0§0", "sidebar", 10);
    t.expect(set("0", &[(1, 10, "§r§0§0§r")]));
    t.team("SB_l-1", EMPTY, EMPTY, Always, None, &[]);
    t.join("SB_l-1", &["§0§1"]);
    t.update_team("SB_l-1", r##"{"text":"","extra":[{"text":"","extra":[{"text":"User: ","color":"#3aa9ff"},{"text":"Tim203","color":"white"}]}]}"##, EMPTY, Always, None);
    t.expect_none();
    t.score("§0§1", "sidebar", 9);
    t.expect(set("0", &[(2, 9, "§bUser: §r§fTim203§r§0§1§r")]));
    t.team("SB_l-2", EMPTY, EMPTY, Always, None, &[]);
    t.join("SB_l-2", &["§0§2"]);
    t.update_team("SB_l-2", r##"{"text":"","extra":[{"text":"","extra":[{"text":"Rank: ","color":"#3aa9ff"},{"text":"\uE1AB ","color":"white"}]}]}"##, EMPTY, Always, None);
    t.expect_none();
    t.score("§0§2", "sidebar", 8);
    t.expect(set("0", &[(3, 8, "§bRank: §r§f\u{E1AB} §r§0§2§r")]));
    t.team("SB_l-3", EMPTY, EMPTY, Always, None, &[]);
    t.join("SB_l-3", &["§0§3"]);
    t.update_team("SB_l-3", EMPTY, EMPTY, Always, None);
    t.expect_none();
    t.score("§0§3", "sidebar", 7);
    t.expect(set("0", &[(4, 7, "§r§0§3§r")]));
    t.team("SB_l-4", EMPTY, EMPTY, Always, None, &[]);
    t.join("SB_l-4", &["§0§4"]);
    t.update_team("SB_l-4", EMPTY, EMPTY, Always, None);
    t.expect_none();
    t.score("§0§4", "sidebar", 6);
    t.expect(set("0", &[(5, 6, "§r§0§4§r")]));
    t.team("SB_l-5", EMPTY, EMPTY, Always, None, &[]);
    t.join("SB_l-5", &["§0§5"]);
    t.update_team("SB_l-5", r##"{"text":"","extra":[{"text":"","color":"dark_blue"}]}"##, EMPTY, Always, None);
    t.expect_none();
    t.score("§0§5", "sidebar", 5);
    t.expect(set("0", &[(6, 5, "§r§0§5§r")]));
    t.team("SB_l-6", EMPTY, EMPTY, Always, None, &[]);
    t.join("SB_l-6", &["§0§6"]);
    t.update_team("SB_l-6", r##"{"text":"","extra":[{"text":"","extra":[{"text":"Lobby: ","color":"#3aa9ff"},{"text":"EU #10","color":"white"}]}]}"##, EMPTY, Always, None);
    t.expect_none();
    t.score("§0§6", "sidebar", 4);
    t.expect(set("0", &[(7, 4, "§bLobby: §r§fEU #10§r§0§6§r")]));
    t.team("SB_l-7", EMPTY, EMPTY, Always, None, &[]);
    t.join("SB_l-7", &["§0§7"]);
    t.update_team("SB_l-7", r##"{"text":"","extra":[{"text":"","extra":[{"text":"Players: ","color":"#3aa9ff"},{"text":"783","color":"white"}]}]}"##, EMPTY, Always, None);
    t.expect_none();
    t.score("§0§7", "sidebar", 3);
    t.expect(set("0", &[(8, 3, "§bPlayers: §r§f783§r§0§7§r")]));
    t.team("SB_l-8", EMPTY, EMPTY, Always, None, &[]);
    t.join("SB_l-8", &["§0§8"]);
    t.update_team("SB_l-8", r##"{"text":"","extra":[{"text":"","color":"dark_green"}]}"##, EMPTY, Always, None);
    t.expect_none();
    t.score("§0§8", "sidebar", 2);
    t.expect(set("0", &[(9, 2, "§r§0§8§r")]));
    t.team("SB_l-9", EMPTY, EMPTY, Always, None, &[]);
    t.join("SB_l-9", &["§0§9"]);
    t.update_team(
        "SB_l-9",
        r##"{"text":"","extra":[{"text":"24/09/24 (g2208)","color":"#777777"}]}"##,
        EMPTY,
        Always,
        None,
    );
    t.expect_none();
    t.score("§0§9", "sidebar", 1);
    t.expect(set("0", &[(10, 1, "§824/09/24 (g2208)§r§0§9§r")]));
    t.team("SB_l-10", EMPTY, EMPTY, Always, None, &[]);
    t.join("SB_l-10", &["§0§a"]);
    t.update_team(
        "SB_l-10",
        r##"{"text":"","extra":[{"text":"play.cubecraft.net","color":"gold"}]}"##,
        EMPTY,
        Always,
        None,
    );
    t.expect_none();
    t.score("§0§a", "sidebar", 0);
    t.expect(set("0", &[(11, 0, "§6play.cubecraft.net§r§0§a§r")]));
    // after this we get a ClientboundPlayerInfoUpdatePacket with the action UPDATE_DISPLAY_NAME,
    // but that one is only shown in the tablist so we don't have to handle that.
    // And after that we get each player's ClientboundPlayerInfoUpdatePacket with also a UPDATE_DISPLAY_NAME,
    // which is also not interesting for us.
    // CubeCraft seems to use two armor stands per player: 1 for the rank badge and 1 for the player name.
    // So the only thing we have to verify is that the nametag is hidden
    t.spawn_player("A_Player", 2);
    assert_eq!(t.expect_spawn(2).0, Some(string("")));
    t.spawn_player("B_Player", 3);
    assert_eq!(t.expect_spawn(3).0, Some(string("")));
    t.spawn_player("E_Player", 4);
    assert_eq!(t.expect_spawn(4).0, Some(string("")));
    t.spawn_player("H_Player", 5);
    assert_eq!(t.expect_spawn(5).0, Some(string("")));
    t.spawn_player("J_Player", 6);
    assert_eq!(t.expect_spawn(6).0, Some(string("")));
    t.spawn_player("K_Player", 7);
    assert_eq!(t.expect_spawn(7).0, Some(string("")));
    t.spawn_player("L_Player", 8);
    assert_eq!(t.expect_spawn(8).0, Some(string("")));
    t.spawn_player("O_Player", 9);
    assert_eq!(t.expect_spawn(9).0, Some(string("")));
}
