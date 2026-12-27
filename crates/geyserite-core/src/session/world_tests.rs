//! What the client sees of the world border, and how frozen ticks and spectators work

use bedrock_protocol_rs::packet::*;

use crate::entity::Vec3f;
use crate::session::GeyserSession;

/// A player in a world with a border at -100 and 100
async fn session(x: f32, z: f32) -> GeyserSession {
    let session = GeyserSession::for_test().await;
    session.world_border().create_static(200.0);
    stand_at(&session, x, z);
    session.sent_packets.lock().clear();
    session
}

fn stand_at(session: &GeyserSession, x: f32, z: f32) {
    session.player_entity().base().set_position(Vec3f::new(x, 64.0, z));
}

fn tick(session: &GeyserSession, ticks: usize) {
    (0..ticks).for_each(|_| session.tick());
}

/// Where the particles of the wall are
fn wall(session: &GeyserSession) -> Vec<(f32, f32, f32)> {
    session
        .take_sent::<LevelEventPacket>()
        .into_iter()
        .filter(|event| event.event_type == level_events::PARTICLE_DENY_BLOCK)
        .map(|event| (event.position.x, event.position.y, event.position.z))
        .collect()
}

fn fog(session: &GeyserSession) -> Vec<Vec<String>> {
    session.take_sent::<PlayerFogPacket>().into_iter().map(|packet| packet.fog_stack).collect()
}

#[tokio::test]
async fn a_wall_is_drawn_once_a_second_close_to_the_border() {
    let session = session(97.0, 10.0).await;

    tick(&session, 20);
    assert_eq!(wall(&session), []);
    tick(&session, 1);
    let particles = wall(&session);
    // Five blocks high and three blocks to each side
    assert_eq!(particles.len(), 5 * 6);
    assert_eq!(particles[0], (100.5, 63.0, 7.0));
    assert_eq!(particles[29], (100.5, 67.0, 12.0));

    tick(&session, 20);
    assert_eq!(wall(&session), []);
    tick(&session, 1);
    assert_eq!(wall(&session).len(), 30);
}

#[tokio::test]
async fn the_wall_ends_at_the_corner_of_the_border() {
    let session = session(-99.0, 99.0).await;
    tick(&session, 21);

    let particles = wall(&session);
    // West: z from 96 to 100, south: x from -100 to -97
    assert_eq!(particles.iter().filter(|(x, ..)| *x == -100.5).count(), 5 * 5);
    assert_eq!(particles.iter().filter(|(.., z)| *z == 100.5).count(), 5 * 4);
    assert!(particles.iter().all(|&(x, _, z)| x >= -100.5 && z <= 100.5));
}

#[tokio::test]
async fn there_is_no_wall_far_from_the_border() {
    let session = session(0.0, 0.0).await;
    tick(&session, 50);
    assert_eq!(wall(&session), []);
    assert_eq!(fog(&session), Vec::<Vec<String>>::new());
}

#[tokio::test]
async fn red_fog_warns_of_the_border() {
    let session = session(96.0, 0.0).await;

    tick(&session, 3);
    assert_eq!(fog(&session), [["minecraft:fog_crimson_forest"]]);
    stand_at(&session, 0.0, 0.0);
    tick(&session, 3);
    assert_eq!(fog(&session), [Vec::<String>::new()]);
}

#[tokio::test]
async fn a_shrinking_border_reaches_the_player() {
    let session = session(50.0, 0.0).await;
    session.world_border().create_moving(200.0, 100.0, 40);

    tick(&session, 20);
    assert_eq!(session.world_border().boundaries(), (-75.0, -75.0, 75.0, 75.0));
    assert_eq!(fog(&session).len(), 0);
    tick(&session, 20);
    assert_eq!(session.world_border().boundaries(), (-50.0, -50.0, 50.0, 50.0));
    assert_eq!(fog(&session).len(), 1);
    tick(&session, 21);
    assert!(wall(&session).iter().any(|particle| particle.0 == 50.5));
}

#[tokio::test]
async fn step_ticks_run_out_even_if_nothing_is_frozen() {
    let session = session(0.0, 0.0).await;
    session.set_step_ticks(2);
    tick(&session, 1);
    assert_eq!(session.step_ticks(), 1);
    session.update_ticking_state(20.0, true);
    tick(&session, 3);
    assert_eq!(session.step_ticks(), 0);
}

/// Only the layer below it has speeds, as in Java
#[tokio::test]
async fn the_layer_of_a_spectator_has_no_speeds() {
    let session = session(0.0, 0.0).await;
    session.set_game_mode(3);
    // Until the server tells them they are 0, in Java too
    session.set_fly_speed(0.05);
    session.set_walk_speed(0.1);
    session.send_adventure_settings();
    let abilities = session.take_sent::<UpdateAbilitiesPacket>().pop().unwrap();
    let speeds: Vec<_> =
        abilities.ability_layers.iter().map(|it| (it.layer_type, it.fly_speed, it.walk_speed)).collect();
    assert_eq!(speeds[0], (AbilityLayerType::Spectator, 0.0, 0.0));
    assert_eq!((speeds[1].1, speeds[1].2), (0.05, 0.1));
}

#[tokio::test]
async fn spectators_see_nothing_about_themselves() {
    let session = session(0.0, 0.0).await;
    session.set_sent_spawn_packet(true);
    session.send_post_start_game_packets();

    session.set_game_mode(3);
    session.set_game_mode(3);
    session.set_game_mode(1);
    session.set_game_mode(0);

    let packets = session.take_sent::<SetHudPacket>();
    let visibilities: Vec<_> = packets.iter().map(|packet| packet.visibility).collect();
    assert_eq!(visibilities, [HudVisibility::Hide, HudVisibility::Reset]);
    assert!(packets.iter().all(|packet| packet.elements.len() == 8));
    assert!(!packets[0].elements.contains(&HudElement::Hotbar));
}
