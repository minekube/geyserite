//! Steering what players ride. The client moves horses and boats itself, the proxy moves the others.

use std::time::Duration;

use anyhow::{bail, ensure, Context, Result};
use bedrock_protocol_rs::packet::{InteractAction, InteractPacket, PlayerAuthInputData as Input};
use bedrock_protocol_rs::types::EntityFlag;
use geyserite_test_harness::client::{Client, ClientState, EntityClick, Keys, SeenEntity};

use crate::live::{position_in, Live, GROUND};
use crate::movement::{arrive, is_where_the_server_thinks, stayed, walk};

const FLOOR: f32 = GROUND as f32;
const HORSE: &str = "Tame:1b,NoAI:0b,equipment:{saddle:{id:\"minecraft:saddle\",count:1}}";

pub async fn horse(live: &Live) -> Result<()> {
    const X: i32 = 6000;
    let steve = arrive(live, X).await?;
    summon(live, "horse", X + 2, HORSE).await?;
    ride(live, &steve, "minecraft:horse").await?;
    drive(live, &steve, "minecraft:horse", 0.2, 60).await?;
    steer(live, &steve, "minecraft:horse", 40, 3.0).await?;
    drive(live, &steve, "minecraft:horse", 0.3, 20).await?;
    get_off(live, &steve).await?;
    steve.leave().await;
    Ok(())
}

pub async fn boat(live: &Live) -> Result<()> {
    const X: i32 = 6100;
    let steve = arrive(live, X).await?;
    live.command(&format!("fill {} {} -2 {} {} 30 minecraft:water", X + 1, GROUND - 1, X + 5, GROUND - 1)).await?;
    summon(live, "oak_boat", X + 2, "").await?;
    ride(live, &steve, "minecraft:boat").await?;
    drive(live, &steve, "minecraft:boat", 0.2, 40).await?;
    leave_vehicle(&steve).await?;
    // They stand on the boat, which the body of this client does not know
    live.teleport(&steve, X, GROUND, 0).await?;
    walks_again(live, &steve).await?;
    steve.leave().await;
    Ok(())
}

/// The boat breaks while they sit in it.
pub async fn boat_breaks(live: &Live) -> Result<()> {
    const X: i32 = 6200;
    let steve = arrive(live, X).await?;
    let alex = live.join_at("Alex", X + 4, 0).await?;
    live.command("item replace entity Alex hotbar.0 with minecraft:diamond_axe").await?;
    for round in 1..=2 {
        summon(live, "oak_boat", X + 2, "").await?;
        ride(live, &steve, "minecraft:boat").await?;
        drive(live, &steve, "minecraft:boat", 0.0, 5).await?;
        alex.until("they see the boat", |state| state.entities_of("minecraft:boat").next().is_some()).await?;
        let boat = find(&alex, "minecraft:boat")?.0;
        for _ in 0..4 {
            alex.click_entity(boat, EntityClick::Attack).await?;
            tokio::time::sleep(Duration::from_millis(600)).await;
        }
        steve
            .until(&format!("the boat {round} is gone"), |state| state.entities_of("minecraft:boat").next().is_none())
            .await?;
        ensure!(steve.state().vehicle.is_none(), "they still sit in a boat that is gone");
        walks_again(live, &steve).await?;
        // Whoever stands there may have taken it
        live.paper.run("kill @e[type=item]").await?;
        live.teleport(&steve, X, GROUND, 0).await?;
    }
    steve.leave().await;
    alex.leave().await;
    Ok(())
}

pub async fn pig(live: &Live) -> Result<()> {
    const X: i32 = 6300;
    let steve = arrive(live, X).await?;
    live.command("item replace entity Steve weapon.mainhand with minecraft:carrot_on_a_stick").await?;
    summon(live, "pig", X + 2, "NoAI:0b,equipment:{saddle:{id:\"minecraft:saddle\",count:1}}").await?;
    ride(live, &steve, "minecraft:pig").await?;
    steer(live, &steve, "minecraft:pig", 60, 3.0).await?;
    get_off(live, &steve).await?;
    steve.leave().await;
    Ok(())
}

pub async fn minecart(live: &Live) -> Result<()> {
    const X: i32 = 6400;
    let steve = arrive(live, X).await?;
    live.command(&format!("fill {0} {1} 0 {0} {1} 40 minecraft:redstone_block", X + 2, GROUND - 1)).await?;
    live.command(&format!(
        "fill {0} {GROUND} 0 {0} {GROUND} 40 minecraft:powered_rail[shape=north_south,powered=true]",
        X + 2
    ))
    .await?;
    summon(live, "minecart", X + 2, "").await?;
    ride(live, &steve, "minecraft:minecart").await?;
    steve.look(0.0, 0.0);
    for _ in 0..60 {
        steve.input(|input| {
            input.motion = (0.0, 1.0);
            input.input_data.insert(Input::Up);
        });
    }
    steve
        .until("the minecart drives", |state| state.entities_of("minecraft:minecart").any(|it| it.position.z > 6.0))
        .await?;
    get_off(live, &steve).await?;
    steve.leave().await;
    Ok(())
}

/// A horse in a minecart goes where the minecart goes, and on from there when that breaks.
pub async fn on_a_vehicle(live: &Live) -> Result<()> {
    const X: i32 = 6500;
    let steve = arrive(live, X).await?;
    summon(live, "horse", X + 2, HORSE).await?;
    summon(live, "minecart", X + 8, "").await?;
    ride(live, &steve, "minecraft:horse").await?;
    live.command("ride @e[type=horse,tag=live,limit=1] mount @e[type=minecart,tag=live,limit=1]").await?;
    let near = |entity: &SeenEntity, x: i32| (entity.position.x - x as f32 - 0.5).abs() < 1.0;
    steve.press(Keys::NONE, 10).await?;
    let start = live.position("@e[type=horse,tag=live,limit=1]").await?;
    ensure!((start[0] - f64::from(X) - 8.5).abs() < 1.0, "the horse is at {start:?} and not in the minecart");

    // The keys do nothing
    push(&steve, "minecraft:horse", 0.2, 20)?;
    steve.press(Keys::NONE, 25).await?;
    let now = live.position("@e[type=horse,tag=live,limit=1]").await?;
    ensure!((now[2] - start[2]).abs() < 0.5, "the horse left the minecart, it is at {now:?}");
    ensure!(steve.state().vehicle.is_some(), "they fell off the horse");

    live.command("kill @e[type=minecart,tag=live]").await?;
    steve.until("the minecart is gone", |state| state.entities_of("minecraft:minecart").next().is_none()).await?;
    steve
        .until("the horse is where the minecart was", |state| {
            state.entities_of("minecraft:horse").any(|it| near(it, X + 8))
        })
        .await?;
    steer(live, &steve, "minecraft:horse", 40, 3.0).await?;
    get_off(live, &steve).await?;
    steve.leave().await;
    Ok(())
}

pub async fn teleports(live: &Live) -> Result<()> {
    const X: i32 = 6600;
    let steve = arrive(live, X).await?;
    summon(live, "horse", X + 2, HORSE).await?;
    ride(live, &steve, "minecraft:horse").await?;
    // The player alone
    live.command(&format!("tp Steve {}.5 {GROUND} 5.5", X + 10)).await?;
    steve.until("they are off the horse", |state| state.vehicle.is_none()).await?;
    steve.until("they are there", |state| (state.feet().x - X as f32 - 10.5).abs() < 0.01).await?;
    walks_again(live, &steve).await?;

    // The horse with the player, several times and while it moves
    live.command(&format!("tp @e[type=horse,tag=live] {}.5 {GROUND} 7.5", X + 10)).await?;
    ride(live, &steve, "minecraft:horse").await?;
    // The server still believes positions that are up to 10 blocks away
    for i in 1..=3 {
        push(&steve, "minecraft:horse", 0.2, 5)?;
        // What the client sends afterwards starts at the new place
        steve.press(Keys::NONE, 5).await?;
        live.command(&format!("tp @e[type=horse,tag=live] {}.5 {GROUND} 0.5", X + 10 + 20 * i)).await?;
        steve
            .until("the horse is teleported", |state| {
                state
                    .entities_of("minecraft:horse")
                    .any(|it| (it.position.x - (X + 10 + 20 * i) as f32 - 0.5).abs() < 1.0)
            })
            .await?;
    }
    steve.press(Keys::NONE, 10).await?;
    live.server_says("execute as Steve on vehicle run data get entity @s Tame", "1b").await?;
    ensure!(steve.state().vehicle.is_some(), "they fell off the horse");
    drive(live, &steve, "minecraft:horse", 0.2, 30).await?;
    get_off(live, &steve).await?;
    steve.leave().await;
    Ok(())
}

/// A happy ghast flies where the player looks, and up while they jump.
pub async fn happy_ghast(live: &Live) -> Result<()> {
    const X: i32 = 6700;
    const GHAST: &str = "minecraft:happy_ghast";
    let steve = arrive(live, X).await?;
    summon(live, "happy_ghast", X + 5, "equipment:{body:{id:\"minecraft:white_harness\",count:1}}").await?;
    ride(live, &steve, GHAST).await?;
    let since = steve.now();
    let from = vehicle(live).await?;
    steve.look(0.0, 0.0);
    for _ in 0..40 {
        steve.input(|input| {
            input.motion = (0.0, 1.0);
            input.input_data.extend([Input::Up, Input::Jumping, Input::JumpDown]);
        });
    }
    steve.press(Keys::NONE, 80).await?;
    let to = vehicle(live).await?;
    ensure!(to[1] - from[1] > 2.0 && to[2] - from[2] > 3.0, "it only flew from {from:?} to {to:?}");
    sees_vehicle_at(&steve, GHAST, to)?;

    // Looking down it goes down
    steve.look(0.0, 60.0);
    for _ in 0..20 {
        steve.input(|input| {
            input.motion = (0.0, 1.0);
            input.input_data.insert(Input::Up);
        });
    }
    steve.press(Keys::NONE, 60).await?;
    let down = vehicle(live).await?;
    ensure!(down[1] < to[1] - 0.5, "it did not go down from {to:?} but to {down:?}");

    // Without keys it stays where it is
    steve.press(Keys::NONE, 30).await?;
    let still = vehicle(live).await?;
    ensure!((0..3).all(|i| (still[i] - down[i]).abs() < 0.2), "it still moves from {down:?} to {still:?}");
    sees_vehicle_at(&steve, GHAST, still)?;
    ensure!(steve.state().vehicle.is_some(), "they fell off");
    stayed(&steve, since)?;
    leave_vehicle(&steve).await?;
    // They stand on it, which the body of this client does not know
    live.teleport(&steve, X, GROUND, 0).await?;
    walks_again(live, &steve).await?;
    steve.leave().await;
    Ok(())
}

/// A nautilus swims and dashes, but not again right away.
pub async fn nautilus(live: &Live) -> Result<()> {
    const X: i32 = 6800;
    const NAUTILUS: &str = "minecraft:nautilus";
    let steve = arrive(live, X).await?;
    for (from, to) in [(0, 20), (21, 40), (41, 60)] {
        live.command(&format!("fill {} {GROUND} {from} {} {} {to} minecraft:water", X + 2, X + 6, GROUND + 4)).await?;
    }
    summon(live, "nautilus", X + 3, "NoAI:0b,equipment:{saddle:{id:\"minecraft:saddle\",count:1}}").await?;
    // Only this makes it tame
    live.command("data modify entity @e[type=nautilus,tag=live,limit=1] Owner set from entity Steve UUID").await?;
    ride(live, &steve, NAUTILUS).await?;
    steer(live, &steve, NAUTILUS, 40, 2.0).await?;

    dashes(live, &steve, NAUTILUS, 15).await?;
    sees_vehicle_at(&steve, NAUTILUS, vehicle(live).await?)?;
    leave_vehicle(&steve).await?;
    // Out of the water
    live.teleport(&steve, X - 20, GROUND, 0).await?;
    walks_again(live, &steve).await?;
    steve.leave().await;
    Ok(())
}

/// A camel dashes along the ground.
pub async fn camel(live: &Live) -> Result<()> {
    const X: i32 = 6900;
    let steve = arrive(live, X).await?;
    summon(live, "camel", X + 2, "NoAI:0b,equipment:{saddle:{id:\"minecraft:saddle\",count:1}}").await?;
    ride(live, &steve, "minecraft:camel").await?;
    let since = steve.now();
    steer(live, &steve, "minecraft:camel", 40, 2.0).await?;
    dashes(live, &steve, "minecraft:camel", 30).await?;
    sees_vehicle_at(&steve, "minecraft:camel", vehicle(live).await?)?;
    stayed(&steve, since)?;
    get_off(live, &steve).await?;
    steve.leave().await;
    Ok(())
}

/// Lets a vehicle dash, once more while it still has to wait, and again afterwards.
async fn dashes(live: &Live, client: &Client, entity: &str, ticks: u32) -> Result<()> {
    let has_cooldown =
        |state: &ClientState| state.entities_of(entity).any(|it| it.metadata.has_flag(EntityFlag::HasDashCooldown));
    let first = dash(live, client, ticks).await?;
    ensure!(first > 3.0, "it only dashed {first} blocks");
    ensure!(has_cooldown(&client.state()), "the client does not know that it can not dash again yet");
    let second = dash(live, client, ticks).await?;
    ensure!(second < first / 2.0, "it dashed {second} blocks again right after {first}");
    client.until("it can dash again", |state| !has_cooldown(state)).await?;
    let third = dash(live, client, ticks).await?;
    ensure!(third > 3.0, "it only dashed {third} blocks after the cooldown");
    Ok(())
}

/// Charges the dash, lets go of the key and returns how far it went after some ticks.
async fn dash(live: &Live, client: &Client, ticks: u32) -> Result<f64> {
    const CHARGE: u32 = 10;
    let from = vehicle(live).await?;
    for _ in 0..CHARGE {
        client.input(|input| input.input_data.extend([Input::Jumping, Input::JumpDown]));
    }
    client.press(Keys::NONE, CHARGE + ticks).await?;
    Ok(vehicle(live).await?[2] - from[2])
}

async fn summon(live: &Live, entity: &str, x: i32, data: &str) -> Result<()> {
    let data = if data.is_empty() { String::new() } else { format!(",{data}") };
    live.command(&format!("summon minecraft:{entity} {x}.5 {GROUND} 0.5 {{Tags:[\"live\"]{data}}}")).await?;
    Ok(())
}

fn find(client: &Client, entity: &str) -> Result<(u64, i64, [f32; 3])> {
    let state = client.state();
    let (id, found) = state
        .entities
        .iter()
        .find(|(_, it)| it.identifier == entity)
        .with_context(|| format!("{} does not see {entity}", client.name()))?;
    Ok((*id, found.unique_id, [found.position.x, found.position.y, found.position.z]))
}

async fn ride(live: &Live, client: &Client, entity: &str) -> Result<()> {
    client.until(&format!("they see {entity}"), |state| state.entities_of(entity).next().is_some()).await?;
    client.click_entity(find(client, entity)?.0, EntityClick::Interact).await?;
    client.until(&format!("they sit on {entity}"), |state| state.vehicle.is_some()).await?;
    live.server_says("execute if data entity Steve RootVehicle", "Test passed").await?;
    client.press(Keys::NONE, 5).await
}

/// The client moves the vehicle and tells where it is, as it does for horses and boats.
fn push(client: &Client, entity: &str, speed: f32, ticks: u16) -> Result<()> {
    let (runtime_id, unique_id, [x, y, z]) = find(client, entity)?;
    let offset = if entity == "minecraft:boat" { 0.375 } else { 0.0 };
    for tick in 1..=ticks {
        client.input(move |input| {
            input.position = (x, y + offset, z + speed * f32::from(tick));
            input.delta = (0.0, -0.0784, speed);
            input.motion = (0.0, 1.0);
            input.vehicle_rotation = (0.0, 0.0);
            input.predicted_vehicle = unique_id;
            input.input_data.extend([Input::Up, Input::InClientPredictedInVehicle]);
        });
    }
    // Nobody tells the client what it knows
    if let Some(vehicle) = client.state().entities.get_mut(&runtime_id) {
        vehicle.position.z += speed * f32::from(ticks);
    }
    Ok(())
}

async fn drive(live: &Live, client: &Client, entity: &str, speed: f32, ticks: u16) -> Result<()> {
    let since = client.now();
    let from = vehicle(live).await?;
    push(client, entity, speed, ticks)?;
    push(client, entity, 0.0, 10)?;
    client.press(Keys::NONE, u32::from(ticks) + 10).await?;
    let to = vehicle(live).await?;
    let expected = from[2] + f64::from(speed) * f64::from(ticks);
    ensure!((to[2] - expected).abs() < 0.3, "the {entity} drove from {from:?} to {to:?} instead of {expected}");
    stayed(client, since)
}

/// The client only sends the keys, the proxy moves the vehicle.
async fn steer(live: &Live, client: &Client, entity: &str, ticks: u32, least: f64) -> Result<()> {
    let from = vehicle(live).await?;
    client.look(0.0, 0.0);
    for _ in 0..ticks {
        client.input(|input| {
            input.motion = (0.0, 1.0);
            input.input_data.insert(Input::Up);
        });
    }
    client.press(Keys::NONE, ticks + 15).await?;
    let to = vehicle(live).await?;
    ensure!(to[2] - from[2] > least, "the {entity} only went from {from:?} to {to:?}");
    sees_vehicle_at(client, entity, to)
}

fn sees_vehicle_at(client: &Client, entity: &str, at: [f64; 3]) -> Result<()> {
    let (_, _, seen) = find(client, entity)?;
    ensure!(
        (0..3).all(|i| (f64::from(seen[i]) - at[i]).abs() < 0.7),
        "the {entity} is at {at:?}, but the client sees it at {seen:?}"
    );
    Ok(())
}

async fn vehicle(live: &Live) -> Result<[f64; 3]> {
    let answer = live.command("execute as Steve on vehicle run data get entity @s Pos").await?;
    position_in(&answer)
}

async fn get_off(live: &Live, client: &Client) -> Result<()> {
    leave_vehicle(client).await?;
    walks_again(live, client).await
}

async fn leave_vehicle(client: &Client) -> Result<()> {
    let runtime_entity_id = {
        let state = client.state();
        let vehicle = state.vehicle.context("they do not ride")?;
        let mut entities = state.entities.iter();
        *entities.find(|(_, it)| it.unique_id == vehicle).context("they do not see what they ride")?.0
    };
    // The proxy sneaks for one tick, as Java Geyser does. A busy server can miss that, so they try again.
    for _ in 0..3 {
        client
            .send(&InteractPacket { action: InteractAction::LeaveVehicle, runtime_entity_id, mouse_position: None })
            .await?;
        if client.until_within(Duration::from_secs(2), "they get off", |state| state.vehicle.is_none()).await.is_ok() {
            return Ok(());
        }
    }
    bail!("they do not get off")
}

async fn walks_again(live: &Live, client: &Client) -> Result<()> {
    client.press(Keys::NONE, 15).await?;
    let from = client.state().feet();
    let since = client.now();
    walk(client, -90.0, 20).await?;
    let to = client.state().feet();
    ensure!(to.x - from.x > 1.0, "they can not walk away from {from:?}");
    ensure!(to.y >= FLOOR - 1.1, "they fell to {}", to.y);
    stayed(client, since)?;
    is_where_the_server_thinks(live, client).await
}
