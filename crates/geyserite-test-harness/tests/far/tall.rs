//! A world of 2,032 blocks. High up it has to be the same game as at its ground, and whoever falls down from there sees
//! where they fall.

use geyserite_test_harness::client::{Body, Keys};
use tokio::time::sleep;

use super::*;

const HEIGHT: i32 = 2032;
const OPTION: &str = "GEYSER_EXTRAS_SHOW_TALL_WORLDS";
/// Where the floors are, from the lowest one
const FLOORS: [i32; 3] = [-48, 896, 1888];
/// The one in the middle ends here
const EDGE: i32 = 32;

const fn start_at(floor: i32) -> World {
    World { start: [8.5, floor as f64, 8.5], height: Some(HEIGHT), terrain: floors_around }
}

/// Stone below each of the floors, and air between them
fn floors_around(position: Vec3d) -> Vec<ClientboundLevelChunkWithLightPacket> {
    let section = |blocks: i16, state: u8| [&blocks.to_be_bytes()[..], &[0, 0, 0, state, 0, 0]].concat();
    let mut chunks: Vec<_> = chunks_around(position).collect();
    for chunk in &mut chunks {
        let is_floor = |y: i32| FLOORS.contains(&y) && (y != FLOORS[1] || chunk.x < EDGE >> 4);
        let sections = (-64..HEIGHT - 64).step_by(16).map(|y| if is_floor(y + 16) { (4096, 1) } else { (0, 0) });
        chunk.chunk_data = sections.flat_map(|(blocks, state)| section(blocks, state)).collect();
    }
    chunks
}

/// What the client doesn't know of where it is, once both know the same place
async fn offset(java: &Java, client: &Client) -> Result<[i32; 3]> {
    let mut offset = [0; 3];
    client
        .until("they are in the same place for the server", |state| {
            let Some(real) = java.positions().ok().and_then(|mut it| it.pop()) else { return false };
            let at = [state.feet().x, state.feet().y, state.feet().z].map(f64::from);
            let distance: [f64; 3] = std::array::from_fn(|i| real[i] - at[i]);
            offset = distance.map(|it| (it / 16.0).round() as i32 * 16);
            (0..3).all(|i| (distance[i] - f64::from(offset[i])).abs() < 0.001)
        })
        .await?;
    Ok(offset)
}

/// Before the first teleport the client is at 0/0, where it has a chunk too.
fn is_at_start(state: &ClientState) -> bool {
    let feet = state.feet();
    // By whole chunks they can be somewhere else
    [feet.x, feet.z].iter().all(|it| (it.rem_euclid(16.0) - 8.5).abs() < 0.01) && state.knows_chunk_of_player()
}

async fn look_around(java: &Java, client: &Client, floor: i32) -> Result<(View, [i32; 3])> {
    let start = start_at(floor).start;
    client.until("they are there", is_at_start).await?;
    let feet = client.state().feet();
    client.walk_to(feet.x + 0.5, feet.z).await?;
    let offset = offset(java, client).await?;
    java.furnish(start, 100)?;
    let everything = |state: &ClientState| state.entities.len() == 3 && !state.block_entities.is_empty();
    client.until("the furniture is there", everything).await?;
    let picked = java.received::<ServerboundPickItemFromBlockPacket>()?.len();
    let block_position = Vector3i { x: 5 - offset[0], y: floor - 1 - offset[1], z: 5 - offset[2] };
    client.send(&BlockPickRequestPacket { block_position, add_user_data: false, hotbar_slot: 0 }).await?;
    client
        .until("the server knows the block", |_| {
            let known = java.received::<ServerboundPickItemFromBlockPacket>().unwrap_or_default();
            known.get(picked).is_some_and(|it| [it.x, it.y, it.z] == [5, floor - 1, 5])
        })
        .await?;
    Ok((view(client, offset, floor - offset[1])?, offset))
}

/// The same with the ground at the height 0
fn from_floor(view: View, floor: i32) -> View {
    let down = |[x, y, z]: [i32; 3]| [x, y - floor, z];
    let entities = view.entities.iter().map(|it| it.replacen(&format!(" {floor} "), " 0 ", 1));
    View {
        blocks: view.blocks.into_iter().map(|(at, it)| (down(at), it)).collect(),
        block_entities: view.block_entities.into_iter().map(|(at, it)| (down(at), it)).collect(),
        entities: entities.collect(),
        spawn: down(view.spawn),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn high_up_it_is_the_same_game() -> Result<()> {
    let [ground, _, top] = FLOORS;
    let game = |name, floor, option| {
        let game = async move |java: &Java, client: &Client| look_around(java, client, floor).await;
        async move { play_with(name, start_at(floor), &[(OPTION, option)], game).await }
    };
    let ((low, home), (high, up)) =
        tokio::try_join!(game("tall-ground", ground, "true"), game("tall-top", top, "true"))?;
    ensure!(home == [0; 3], "at the ground the client is moved by {home:?}");
    ensure!(up[1] == HEIGHT - 576, "the client has to see the highest blocks, but is moved by {up:?}");
    let (low, high) = (from_floor(low, ground), from_floor(high, top));
    ensure!(low.blocks.values().collect::<BTreeSet<_>>().len() == 5, "there is not enough to see: {:?}", low.blocks);
    ensure!(low.block_entities.len() == 2 && low.entities.len() == 3, "there is not enough to see: {low:?}");
    let rows = |view: &View| {
        let ends = view.blocks.iter().filter(|([_, _, z], _)| *z % 16 == 0);
        ends.map(|(at, block)| format!("{at:?} {block}")).collect::<Vec<_>>()
    };
    ensure!(low.blocks == high.blocks, "at the ground they see {:?}, and at the top {:?}", rows(&low), rows(&high));
    ensure!(low == high, "at the ground they see {low:?}, and at the top {high:?}");

    let (without, _) = game("tall-off", top, "false").await?;
    ensure!(
        from_floor(without, top).blocks != low.blocks,
        "it sees everything without the option, so this proves nothing"
    );
    Ok(())
}

/// From one floor over the edge to the ground, nearly a kilometer below
#[tokio::test(flavor = "multi_thread")]
async fn a_long_fall_ends_at_the_ground() -> Result<()> {
    let [ground, middle, _] = FLOORS;
    let fall = async |java: &Java, client: &Client| {
        client.until("they are there", is_at_start).await?;
        client.state().body = Some(Body::default());
        client.look(-90.0, 0.0);
        client.press(Keys::NONE, 5).await?;
        let stands = client.state().body.as_ref().is_some_and(|it| it.on_ground);
        ensure!(stands, "they don't stand on the floor, but are at {:?}", client.state().feet());
        let teleports = client.state().teleports;
        // Over the edge, and then only the speed that they have
        client.press(Keys::WALK, 160).await?;
        let mut hidden = None;
        client
            .until_within(Duration::from_secs(40), "they are at the ground", |state| {
                let y = state.feet().y;
                if !state.height_of(0).has(y.floor() as i32) {
                    hidden = Some(y);
                }
                state.body.as_ref().is_some_and(|it| it.on_ground)
                    && java.positions().is_ok_and(|it| it.last().is_some_and(|it| it[1] < 0.0))
            })
            .await?;
        ensure!(hidden.is_none(), "they were at {hidden:?}, where the client has no world");
        let moves = client.state().teleports - teleports;
        ensure!((2..=6).contains(&moves), "their heights moved {moves} times");
        sleep(Duration::from_millis(500)).await;
        ensure!(offset(java, client).await? == [0; 3], "at the ground everything is as usual again");

        let heights: Vec<_> = java.positions()?.iter().map(|it| it[1]).collect();
        ensure!(heights.last() == Some(&f64::from(ground)), "they landed at {:?}", heights.last());
        for step in heights.windows(2) {
            ensure!((-0.001..3.93).contains(&(step[0] - step[1])), "a jump from {step:?}");
        }
        Ok(())
    };
    play_with("tall-fall", start_at(middle), &[(OPTION, "true")], fall).await
}
