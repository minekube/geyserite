//! Books and signs that players write

use anyhow::{ensure, Result};
use bedrock_protocol_rs::packet::*;
use bedrock_protocol_rs::types::Vector3i;
use geyserite_test_harness::client::{Client, INVENTORY};
use nbtx::{NbtMap, Value};
use tokio::time::sleep;

use crate::catalog::describe_item;
use crate::live::{Live, GROUND};

/// How long the proxy waits between two updates of a book, which it only sends when the player does
/// something
const BETWEEN_EDITS: std::time::Duration = std::time::Duration::from_millis(1100);

fn edit(action: BookEditAction, page_number: i32, text: &str) -> BookEditPacket {
    BookEditPacket { action, page_number, text: text.to_owned(), ..Default::default() }
}

async fn walk_on(client: &Client, x: i32) -> Result<()> {
    sleep(BETWEEN_EDITS).await;
    let here = client.state().feet().x;
    let there = x as f32 + if here < x as f32 + 1.0 { 1.5 } else { 0.5 };
    client.walk_to(there, 0.5).await
}

pub async fn book(live: &Live) -> Result<()> {
    use BookEditAction::{AddPage, DeletePage, ReplacePage, SignBook, SwapPages};
    const X: i32 = 3900;
    let steve = live.join_at("Steve", X, 0).await?;
    live.give(&steve, 2, "minecraft:writable_book").await?;
    steve.hold(2).await?;
    let writes = |packet: BookEditPacket| {
        let steve = &steve;
        async move { steve.send(&packet).await }
    };
    let pages = |pages: &[&str]| {
        let pages: Vec<_> = pages.iter().map(|page| format!("{{raw:{page:?}}}")).collect();
        format!(
            "id:\"minecraft:writable_book\",components:{{\"minecraft:writable_book_content\":{{pages:[{}]}}}}",
            pages.join(",")
        )
    };
    writes(edit(ReplacePage, 0, "one")).await?;
    walk_on(&steve, X).await?;
    live.has(&steve, 2, &pages(&["one"])).await?;
    // Several at once are one update for the server
    writes(edit(AddPage, 1, "two")).await?;
    writes(edit(AddPage, 2, "thr\u{e9}\u{e9} \u{1f600}")).await?;
    writes(BookEditPacket { secondary_page_number: 1, ..edit(SwapPages, 0, "") }).await?;
    walk_on(&steve, X).await?;
    live.has(&steve, 2, &pages(&["two", "one", "thr\u{e9}\u{e9} \u{1f600}"])).await?;
    writes(edit(DeletePage, 1, "")).await?;
    walk_on(&steve, X).await?;
    live.has(&steve, 2, &pages(&["two", "thr\u{e9}\u{e9} \u{1f600}"])).await?;
    // As long as a page of the client can be
    let long = "abcde fgh ".repeat(25) + "123456";
    writes(edit(ReplacePage, 1, &long)).await?;
    walk_on(&steve, X).await?;
    live.has(&steve, 2, &pages(&["two", &long])).await?;

    sleep(BETWEEN_EDITS).await;
    writes(BookEditPacket { title: "My Book".to_owned(), author: "Steve".to_owned(), ..edit(SignBook, 0, "") }).await?;
    let signed = format!(
        "id:\"minecraft:written_book\",components:{{\"minecraft:written_book_content\":{{title:{{raw:\"My Book\"}},author:\"Steve\",pages:[{{raw:\"two\"}},{{raw:{long:?}}}]}}}}"
    );
    live.has(&steve, 2, &signed).await?;
    steve.until("they have a written book", |state| state.slot(INVENTORY, 2).0 == "minecraft:written_book").await?;
    let seen = describe_item(&steve.state(), 2)?;
    for part in ["title:\"My Book\"", "author:\"Steve\"", &format!("text:{long:?}")] {
        ensure!(seen.contains(part), "{part} is not in {seen}");
    }
    steve.leave().await;
    Ok(())
}

/// A page of Java can be longer than the client knows. Its end must not get lost.
pub async fn long_pages(live: &Live) -> Result<()> {
    const X: i32 = 3920;
    let steve = live.join_at("Steve", X, 0).await?;
    let long = "0123456789".repeat(30);
    let content = format!("minecraft:writable_book[writable_book_content={{pages:[\"{long}\",\"short\"]}}]");
    live.give(&steve, 0, &content).await?;
    steve.hold(0).await?;
    let seen = describe_item(&steve.state(), 0)?;
    ensure!(seen.contains(&long[..256]) && !seen.contains(&long[..257]), "the client knows {seen}");
    let is_kept =
        format!("components:{{\"minecraft:writable_book_content\":{{pages:[{{raw:\"{long}\"}},{{raw:\"new\"}}]}}}}");

    let since = steve.now();
    steve.send(&edit(BookEditAction::ReplacePage, 0, "gone")).await?;
    steve
        .packet::<InventorySlotPacket>(since, "they get the old page again", |it| {
            it.container_id == INVENTORY && it.slot == 0
        })
        .await?;
    steve.send(&edit(BookEditAction::ReplacePage, 1, "new")).await?;
    walk_on(&steve, X).await?;
    live.has(&steve, 0, &is_kept).await?;
    ensure!(describe_item(&steve.state(), 0)?.contains(&long[..256]), "the client does not see the long page anymore");
    steve.leave().await;
    Ok(())
}

/// Two players read a book on a lectern. The client shows two pages at once.
pub async fn lectern(live: &Live) -> Result<()> {
    const X: i32 = 3980;
    let steve = live.join_at("Steve", X, 0).await?;
    let alex = live.join_at("Alex", X + 1, 0).await?;
    let pages = r#"pages:["one","two","three","four","five"]"#;
    let book = format!(
        "id:\"minecraft:written_book\",count:1,components:{{\"minecraft:written_book_content\":{{title:\"T\",author:\"A\",{pages}}}}}"
    );
    live.open(&steve, X, &format!("lectern[has_book=true]{{Book:{{{book}}},Page:0}}"), ContainerType::Lectern).await?;
    let shows = |client: &Client, page: i32| {
        let tag = client.state().block_entities.get(&(X, GROUND, 2)).cloned();
        tag.is_some_and(|it| it.get_int("page") == Some(page) && it.get_int("totalPages") == Some(5))
    };
    ensure!(shows(&steve, 0), "Steve sees {:?}", steve.state().block_entities.get(&(X, GROUND, 2)));
    live.open_again(&alex, X, ContainerType::Lectern).await?;
    for page in [1, 2, 1, 0] {
        let turn = LecternUpdatePacket {
            page,
            total_pages: 5,
            block_position: Vector3i::new(X, GROUND, 2),
            dropping_book: false,
        };
        steve.send(&turn).await?;
        live.has_data(&format!("block {X} {GROUND} 2 {{Page:{}}}", 2 * page)).await?;
        for client in [&steve, &alex] {
            client
                .until(&format!("they see the pages {page}"), |state| {
                    let tag = state.block_entities.get(&(X, GROUND, 2));
                    tag.is_some_and(|it| it.get_int("page") == Some(page.into()))
                })
                .await?;
        }
    }
    // The page that is open already means that they close it
    let close = LecternUpdatePacket {
        page: 0,
        total_pages: 5,
        block_position: Vector3i::new(X, GROUND, 2),
        dropping_book: false,
    };
    for client in [&steve, &alex] {
        client.send(&close).await?;
    }
    sleep(std::time::Duration::from_millis(500)).await;

    // A hit takes the book out
    steve.break_block(X, GROUND, 2, 1);
    live.server_says(&format!("execute if block {X} {GROUND} 2 minecraft:lectern[has_book=false]"), "Test passed")
        .await?;
    steve
        .until("they have the book", |state| {
            (0..36).any(|slot| state.slot(INVENTORY, slot).0 == "minecraft:written_book")
        })
        .await?;
    live.command(&format!("setblock {X} {GROUND} 2 minecraft:air")).await?;
    steve.leave().await;
    alex.leave().await;
    Ok(())
}

pub async fn sign(live: &Live) -> Result<()> {
    const X: i32 = 3940;
    let steve = live.join_at("Steve", X, 0).await?;
    // The server remembers where they looked the last time, and that decides where the front of the sign is
    live.command(&format!("tp Steve {X}.5 {GROUND} 0.5 0 0")).await?;
    steve.until("they look at the south", |state| state.yaw.abs() < 1.0).await?;
    let alex = live.join_at("Alex", X + 3, 0).await?;
    let at = (X, GROUND, 3);
    live.command(&format!("fill {X} {GROUND} 2 {X} {GROUND} 6 minecraft:air")).await?;
    live.give(&steve, 0, "minecraft:oak_sign 2").await?;
    steve.hold(0).await?;
    // They look away from the north, so the front is towards them
    let since = steve.now();
    steve.click_block(X, GROUND - 1, 3).await?;
    opens(&steve, since, at, true).await?;
    writes(&steve, "Sign", at, "FrontText", "Hello\nWorld").await?;
    live.has_data(&format!("block {X} {GROUND} 3 {{front_text:{{messages:[\"Hello\",\"World\",\"\",\"\"]}}}}")).await?;
    alex.until("Alex can read it", |state| {
        state.block_entities.get(&at).is_some_and(|sign| format!("{sign:?}").contains("Hello\\nWorld"))
    })
    .await?;

    // The other side is edited from behind
    live.teleport(&steve, X, GROUND, 5).await?;
    let since = steve.now();
    steve.click_block(X, GROUND, 3).await?;
    opens(&steve, since, at, false).await?;
    writes(&steve, "Sign", at, "BackText", "This line does not fit on the sign").await?;
    live.has_data(&format!("block {X} {GROUND} 3 {{front_text:{{messages:[\"Hello\",\"World\",\"\",\"\"]}}}}")).await?;
    live.has_data(&format!(
        "block {X} {GROUND} 3 {{back_text:{{messages:[\"This line does\",\"not fit on the\",\"sign\",\"\"]}}}}"
    ))
    .await?;

    // Nobody can change a sign with wax
    live.command(&format!("data merge block {X} {GROUND} 3 {{is_waxed:1b}}")).await?;
    steve
        .until("they see the wax", |state| {
            state.block_entities.get(&at).is_some_and(|sign| sign.get_byte("IsWaxed") == Some(1))
        })
        .await?;
    let since = steve.now();
    steve.click_block(X, GROUND, 3).await?;
    writes(&steve, "Sign", at, "BackText", "No").await?;
    sleep(std::time::Duration::from_millis(500)).await;
    ensure!(steve.packets::<OpenSignPacket>(since).is_empty(), "a sign with wax opens");
    live.has_data(&format!(
        "block {X} {GROUND} 3 {{back_text:{{messages:[\"This line does\",\"not fit on the\",\"sign\",\"\"]}}}}"
    ))
    .await?;

    // Hanging signs are narrower
    live.command(&format!("setblock {X} {GROUND} 3 minecraft:air")).await?;
    live.command(&format!("setblock {X} {} 3 minecraft:stone", GROUND + 1)).await?;
    live.command(&format!("setblock {X} {GROUND} 3 minecraft:oak_hanging_sign[rotation=0]")).await?;
    steve
        .until("the hanging sign is there", |state| state.block(at.0, at.1, at.2) == Some("minecraft:oak_hanging_sign"))
        .await?;
    live.command("clear Steve").await?;
    steve.until("they have nothing in their hand", |state| state.slot(INVENTORY, 0).1 == 0).await?;
    let since = steve.now();
    steve.click_block(X, GROUND, 3).await?;
    opens(&steve, since, at, true).await?;
    writes(&steve, "HangingSign", at, "FrontText", "One two three").await?;
    live.has_data(&format!("block {X} {GROUND} 3 {{front_text:{{messages:[\"One two\",\"three\",\"\",\"\"]}}}}"))
        .await?;
    live.command(&format!("fill {X} {GROUND} 3 {X} {} 3 minecraft:air", GROUND + 1)).await?;
    steve.leave().await;
    alex.leave().await;
    Ok(())
}

async fn opens(
    client: &Client,
    since: geyserite_test_harness::client::Moment,
    (x, y, z): (i32, i32, i32),
    is_front: bool,
) -> Result<()> {
    let opened = client.packet::<OpenSignPacket>(since, "the sign opens", |_| true).await?;
    ensure!((opened.position.x, opened.position.y, opened.position.z) == (x, y, z), "another sign opens: {opened:?}");
    ensure!(opened.is_front == is_front, "the wrong side of the sign opens");
    Ok(())
}

/// Closes the sign with a text on one side, as the client does it.
async fn writes(client: &Client, id: &str, (x, y, z): (i32, i32, i32), side: &str, text: &str) -> Result<()> {
    let text = NbtMap::builder().put_string("Text", text).build();
    let tag =
        NbtMap::builder().put_string("id", id).put_int("x", x).put_int("y", y).put_int("z", z).put_compound(side, text);
    let data = nbtx::to_net_bytes(&Value::Compound(tag.build().into_map()))?;
    client.send(&BlockEntityDataPacket { block_position: Vector3i::new(x, y, z), data }).await
}
