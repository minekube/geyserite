//! What the provider hears about its players.

use std::net::SocketAddr;

use super::*;
use crate::network::external_signaling::GameOutcome;

fn arrived(server: &Server, ticket: &str) {
    arrived_from(server, ticket, None);
}

fn arrived_from(server: &Server, ticket: &str, address: Option<SocketAddr>) {
    server.host.report(&ticket.into(), "ticket.data_channels_open", "both_channels_open", address);
}

fn tickets(state: &State) -> Vec<&str> {
    state.events.iter().map(|event| event["ticketId"].as_str().unwrap()).collect()
}

/// Waits until everything that is left is saved, but not sent.
async fn saved(home: &Home, count: usize) {
    let is_saved = || home.state()["pendingEvents"].as_array().is_some_and(|pending| pending.len() == count);
    until(is_saved).await;
    pause(Duration::from_millis(50)).await;
}

#[tokio::test(start_paused = true)]
async fn reports_go_out_together_after_ten_seconds() {
    let clock = StoppedClock::new();
    let provider = FakeProvider::start().await;
    let home = Home::new();
    let server = home.started(&provider).await;
    arrived(&server, "first");
    clock.pass(SECOND).await;
    saved(&home, 1).await;
    arrived(&server, "second");
    assert!(server.client.report_game_outcome("third", GameOutcome::Rejected, "unsupported_version"));
    clock.pass(SECOND).await;
    saved(&home, 3).await;
    // Ten seconds from the first one on
    clock.pass(GATHERING.saturating_sub(2 * SECOND)).await;
    assert_eq!(provider.state().count("outcomes"), 0);
    clock.pass(SECOND).await;
    eventually(&provider, |state| state.events.len() == 3).await;
    assert_eq!(tickets(&provider.state()), ["first", "second", "third"]);
    assert_eq!(provider.state().count("outcomes"), 1);
    let rejected = provider.state().events[2].clone();
    assert_eq!(rejected["stage"], "ticket.game_rejected");
    assert_eq!(rejected["reason"], "unsupported_version");
    assert!(super::super::unix_millis().abs_diff(rejected["occurredAt"].as_u64().unwrap()) < 10_000);
    let client = server.client;
    client.stop().await;
    assert!(!client.report_game_outcome("late", GameOutcome::Joined, "play_ready"));
}

const GATHERING: Duration = Duration::from_secs(10);
/// How often the host looks whether there is something to send.
const SECOND: Duration = Duration::from_secs(1);

#[tokio::test(start_paused = true)]
async fn a_full_batch_does_not_wait_and_a_burst_goes_out_in_batches() {
    let clock = StoppedClock::new();
    let provider = FakeProvider::start().await;
    let home = Home::new();
    let server = home.started(&provider).await;
    for index in 0..250 {
        arrived(&server, &format!("burst-{index}"));
    }
    for sent in [100, 200] {
        clock.pass(SECOND).await;
        eventually(&provider, |state| state.events.len() == sent).await;
    }
    assert_eq!(provider.state().count("outcomes"), 2);
    server.client.drain().await.unwrap();
    assert_eq!(provider.state().events.len(), 250);
    assert_eq!(home.state()["pendingEvents"], json!([]));
    server.stop().await;
}

#[tokio::test]
async fn an_outage_keeps_the_reports_and_not_the_heartbeats() {
    let provider = FakeProvider::start().await;
    provider.state().extensions =
        Some(json!({"dev.opencollab.nxs.connectivity": {"version": 1, "critical": false, "data": {}}}));
    provider.state().refuse("outcomes", u32::MAX, 503, json!({}), None);
    let home = Home::new();
    let server = home.started(&provider).await;
    arrived_from(&server, "player", "[2001:db8::1234]:54321".parse().ok());
    saved(&home, 1).await;
    skip(GATHERING).await;
    eventually(&provider, |state| state.count("outcomes") == 1).await;
    let before = provider.state().heartbeats.len();
    eventually(&provider, |state| state.heartbeats.len() >= before + 2).await;
    assert_eq!(provider.state().count("outcomes"), 1);
    assert_eq!(home.state()["pendingEvents"][0]["remoteAddress"], "2001:db8::1234");
    assert_eq!(server.logged.at(Level::WARN, "Cannot send connection reports").len(), 1);

    provider.state().refusals.clear();
    server.stop().await;
    let state = provider.state();
    assert_eq!(tickets(&state), ["player"]);
    assert_eq!(state.events[0]["remoteAddress"], "2001:db8::1234");
    assert_eq!(state.events[0]["remotePort"], 54321);
}

#[tokio::test]
async fn addresses_go_only_to_providers_that_check_connections() {
    let provider = FakeProvider::start().await;
    let server = Home::new().started(&provider).await;
    arrived_from(&server, "player", "8.8.8.8:54321".parse().ok());
    server.client.drain().await.unwrap();
    let fields: Vec<String> = provider.state().events[0].as_object().unwrap().keys().cloned().collect();
    assert_eq!(fields.len(), 4, "{fields:?}");
    assert!(!fields.iter().any(|field| field.starts_with("remote")));
    server.stop().await;
}

#[tokio::test]
async fn reports_the_provider_never_takes_are_dropped() {
    let provider = FakeProvider::start().await;
    provider.state().refuse("outcomes", 1, 400, json!({"code": "invalid_outcomes"}), None);
    let home = Home::new();
    let server = home.started(&provider).await;
    arrived(&server, "rejected");
    server.client.drain().await.unwrap();
    assert_eq!(home.state()["pendingEvents"], json!([]));
    assert_eq!(server.logged.at(Level::DEBUG, "Dropped 1 rejected reports: invalid_outcomes").len(), 1);
    arrived(&server, "accepted");
    server.client.drain().await.unwrap();
    assert_eq!(tickets(&provider.state()), ["accepted"]);
    server.stop().await;
}

#[tokio::test]
async fn a_failed_player_warns_unless_that_was_said_already() {
    let provider = FakeProvider::start().await;
    let server = Home::new().started(&provider).await;
    for reason in ["timeout", "assisted_failed"] {
        server.host.report(&reason.into(), "ticket.failed", reason, None);
    }
    server.client.drain().await.unwrap();
    assert_eq!(provider.state().events.len(), 2);
    assert_eq!(server.logged.at(Level::WARN, "A player could not connect to the server.").len(), 1);
    server.stop().await;
}
