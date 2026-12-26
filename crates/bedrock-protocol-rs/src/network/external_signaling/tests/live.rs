//! The live connection, and what a host does without it.

use super::*;
use crate::network::external_signaling::exchange::{Reply, PENDING};
use crate::network::external_signaling::issuing::TestKey;
use crate::network::external_signaling::testing::assisted_join;

const CONNECTIVITY: &str = "dev.opencollab.nxs.connectivity";

async fn live_provider() -> FakeProvider {
    let provider = FakeProvider::start().await;
    provider.state().extensions =
        Some(json!({"dev.opencollab.nxs.websocket": {"version": 1, "critical": false, "data": {}}}));
    provider.state().check_in = 900_000;
    provider
}

/// Assisted joins are what the live connection is for. They need a public address.
fn assisted(provider: &FakeProvider) -> Settings {
    Settings { assisted_joins: true, advertised_addresses: vec!["8.8.8.8".to_owned()], ..with_token(provider) }
}

async fn open(home: &Home, provider: &FakeProvider) -> Server {
    home.open_with(assisted(provider), |_| {}).await
}

async fn started(home: &Home, provider: &FakeProvider) -> Server {
    open(home, provider).await.started().await
}

/// Whether the last operation came over the live connection.
fn was_live(provider: &FakeProvider) -> bool {
    provider.state().operations.last().unwrap().1
}

fn seen(provider: &FakeProvider, operation: &str, live: bool) -> usize {
    provider.state().operations.iter().filter(|(seen, over)| seen == operation && *over == live).count()
}

#[tokio::test(start_paused = true)]
async fn signed_operations_use_the_live_connection_and_https_when_it_breaks() {
    let _clock = StoppedClock::new();
    let provider = live_provider().await;
    let home = Home::new();
    let server = started(&home, &provider).await;
    assert!(seen(&provider, "heartbeat", true) > 0);
    assert_eq!(seen(&provider, "heartbeat", false), 0);
    assert_eq!((seen(&provider, "register", false), seen(&provider, "complete", false)), (1, 1));

    provider.state().drops_reply_to = Some("rotate");
    server.client.rotate_machine_key().await.unwrap();
    assert_eq!((seen(&provider, "rotate", true), seen(&provider, "rotate", false)), (1, 1));
    assert_eq!(seen(&provider, "retire", false), 1, "it does not connect again right away");
    assert_eq!(provider.state().repeated, 1);
    assert_eq!(home.state().get(PENDING), None);
    assert!(server.host.is_serving());
    server.stop().await;

    let settings = Settings { deregister_on_shutdown: true, ..assisted(&provider) };
    let mut server = home.open_with(settings, |_| {}).await;
    assert_eq!(server.registered().await.unwrap().generation, 2);
    // A slow machine is still busy with the first server when that may connect again
    let mut generations = provider.state().connected.clone();
    generations.dedup();
    assert_eq!(generations, [1, 2]);
    server.stop().await;
    assert_eq!(seen(&provider, "deregister", true), 1);
}

#[tokio::test]
async fn there_is_no_live_connection_without_a_use_or_an_offer() {
    for offered in [false, true] {
        let provider = live_provider().await;
        if !offered {
            provider.state().extensions = None;
        }
        let settings = Settings { assisted_joins: !offered, ..assisted(&provider) };
        let server = Home::new().open_with(settings, |_| {}).await.started().await;
        assert_eq!(provider.state().upgrades, 0);
        assert!(!was_live(&provider));
        server.stop().await;
    }
}

#[tokio::test]
async fn a_refused_connection_warns_once_and_comes_back() {
    let provider = live_provider().await;
    provider.state().upgrade_refused = true;
    let home = Home::new();
    let server = started(&home, &provider).await;
    assert_eq!(provider.state().upgrades, 1, "the first heartbeats are no reason to try over and over");
    assert_eq!(home.state().get(PENDING), None);
    skip(Duration::from_secs(1)).await;
    server.heartbeat().await.unwrap();
    assert_eq!(provider.state().upgrades, 2);
    assert_eq!(server.logged.at(Level::WARN, "Lost the live connection").len(), 1);
    assert_eq!(server.logged.at(Level::DEBUG, "Lost the live connection").len(), 1);

    provider.state().upgrade_refused = false;
    skip(Duration::from_secs(2)).await;
    server.heartbeat().await.unwrap();
    assert!(was_live(&provider));
    server.heartbeat().await.unwrap();
    assert_eq!(server.logged.at(Level::INFO, "Reconnected to the signaling service.").len(), 1);
    server.stop().await;
}

#[tokio::test]
async fn an_operation_without_an_outcome_needs_the_registration_recovered() {
    let provider = live_provider().await;
    let home = Home::new();
    let server = started(&home, &provider).await;
    provider.state().drops_reply_to = Some("rotate");
    provider.state().about_repeated = Some(Reply { status: 503, ..Reply::default() });
    assert!(server.client.rotate_machine_key().await.is_err());
    let candidate = home.state()["pendingPrivateKey"].clone();
    assert!(candidate.is_string() && home.state().get(PENDING).is_some());
    assert!(server.client.rotate_machine_key().await.is_err());
    assert_eq!(home.state()["pendingPrivateKey"], candidate, "the provider may use it by now");

    provider.state().about_repeated = None;
    server.stop().await;
    let server = started(&home, &provider).await;
    assert_eq!((home.state().get(PENDING), home.state().get("pendingPrivateKey")), (None, None));
    assert_eq!(home.state()["privateKey"], candidate);
    assert_eq!(home.state()["registration"]["keyId"], provider.state().registration.as_ref().unwrap()["keyId"]);
    server.stop().await;
}

#[tokio::test]
async fn a_heartbeat_without_an_outcome_recovers_before_the_next() {
    let provider = live_provider().await;
    let home = Home::new();
    let server = started(&home, &provider).await;
    provider.state().drops_reply_to = Some("heartbeat");
    let refusal = Reply { status: 400, body: r#"{"code":"invalid_heartbeat"}"#.to_owned(), ..Reply::default() };
    provider.state().about_repeated = Some(refusal);
    assert!(server.client.drain().await.is_err());
    assert!(home.state().get(PENDING).is_some());
    server.client.drain().await.unwrap();
    assert_eq!(provider.state().generation, 2);
    assert_eq!(home.state().get(PENDING), None);
    assert_eq!(provider.state().last_heartbeat()["acceptingPlayers"], false);
    server.stop().await;
}

#[tokio::test]
async fn a_clear_refusal_leaves_nothing_open() {
    let provider = live_provider().await;
    let home = Home::new();
    let server = started(&home, &provider).await;
    provider.state().refuse("heartbeat", 1, 400, json!({"code": "invalid_heartbeat"}), None);
    let refused = server.heartbeat().await.unwrap_err();
    assert_eq!(refused.to_string(), "Provider request failed: 400 invalid_heartbeat");
    assert_eq!(home.state().get(PENDING), None);
    provider.state().refuse("heartbeat", 1, 429, json!({"code": "rate_limited"}), None);
    server.heartbeat().await.unwrap();
    assert!(was_live(&provider));
    assert_eq!(provider.state().generation, 1);
    assert_eq!(provider.state().upgrades, 1);
    server.stop().await;
}

#[tokio::test]
async fn a_broken_answer_is_asked_for_again_over_https() {
    let provider = live_provider().await;
    provider.state().broken_reply = Some(
        r#"{"kind":"response","id":"AAAAAAAAAAAAAAAA","id":"BBBBBBBBBBBBBBBB","status":200,"headers":{},"body":"{}"}"#
            .to_owned(),
    );
    let home = Home::new();
    let server = started(&home, &provider).await;
    assert_eq!(provider.state().repeated, 1);
    assert_eq!(home.state().get(PENDING), None);
    server.stop().await;
}

#[tokio::test]
async fn unknown_messages_and_headers_are_fine_but_no_header_twice() {
    let provider = live_provider().await;
    provider.state().before_reply = Some(r#"{"kind":"later-push","data":{}}"#.to_owned());
    provider.state().reply_headers.insert("Content-Type".to_owned(), "application/json".into());
    provider.state().reply_headers.insert("X-Example-Receipt".to_owned(), "recorded".into());
    let server = started(&Home::new(), &provider).await;
    assert!(was_live(&provider));
    assert_eq!(provider.state().repeated, 0);
    provider.state().reply_headers.insert("content-type".to_owned(), "application/json".into());
    server.heartbeat().await.unwrap();
    assert!(!was_live(&provider));
    assert_eq!(provider.state().repeated, 1);
    provider.state().reply_headers.clear();
    server.stop().await;
}

#[tokio::test]
async fn a_recovered_start_keeps_what_an_old_acknowledgement_said() {
    for live in [true, false] {
        let provider = live_provider().await;
        let home = Home::new();
        let settings = || Settings { assisted_joins: live, ..assisted(&provider) };
        home.open_with(settings(), |_| {}).await.started().await.stop().await;
        let mut state = home.state();
        state["profilePublishedAt"] = 1.into();
        state["keyRequestId"] = "7f1f3f4e-4f1e-4d43-8b1e-6f3b0f1c9a55".into();
        home.write(&state);
        let retire_after = super::super::unix_millis() + 300_000;
        provider.state().retirements = Some(json!([{"keyId": "T001", "retireAfter": retire_after}]));

        let mut server = home.open_with(settings(), |_| {}).await;
        let before = provider.state().heartbeats.len();
        let (announcer, path) = (server.announcer.clone(), home.path().join("provider-state.json"));
        let between = Arc::new(Mutex::new(None));
        let seen_between = between.clone();
        provider.state().on_heartbeat = Some(Box::new(move |state| {
            match state.heartbeats.len() - before {
                1 => {
                    announcer.move_away();
                    state.retirements = None;
                }
                2 => *between.lock().unwrap() = serde_json::from_slice::<Value>(&std::fs::read(&path).unwrap()).ok(),
                _ => {}
            }
        }));
        assert_eq!(server.registered().await.unwrap().generation, 2);
        let between = seen_between.lock().unwrap().take().unwrap();
        assert_eq!(between["profilePublishedAt"], 1, "nobody was told about the old endpoints");
        assert_eq!(between.get("keyRequestId"), None);
        assert_eq!(between["ticketKeys"][0]["retireAfter"], retire_after);
        assert!(holds(&server, "T001") && holds(&server, "T002"));
        assert!(home.state()["profilePublishedAt"].as_u64().unwrap() > 1);
        assert_eq!(home.state().get(PENDING), None);
        assert_eq!(was_live(&provider), live);
        provider.state().on_heartbeat = None;
        server.stop().await;
    }
}

#[tokio::test]
async fn says_from_the_start_whether_it_helps_players_to_connect() {
    for enabled in [false, true] {
        let provider = live_provider().await;
        let settings = Settings { assisted_joins: enabled, ..assisted(&provider) };
        let server = Home::new().open_with(settings, |_| {}).await.started().await;
        let families = provider.state().last_profile["statelessAdmission"].get("assistedFamilies").cloned();
        assert_eq!(families, enabled.then(|| json!([4])));
        assert_eq!(server.client.published().unwrap().assisted_families.len(), usize::from(enabled));
        let revision = provider.state().profile_revision;

        // What the checks found changes nothing about that
        let now = super::super::unix_millis();
        for outcome in ["unknown", "not-established", "established", "unavailable"] {
            let check = json!({"family": 4, "outcome": outcome, "checkedAt": now, "expiresAt": now + 60_000});
            let data = json!({"candidateRevision": 1, "checks": [check]});
            provider.state().extensions.as_mut().unwrap()[CONNECTIVITY] =
                json!({"version": 1, "critical": false, "data": data});
            server.heartbeat().await.unwrap();
        }
        assert_eq!(provider.state().profile_revision, revision);
        assert_eq!(provider.state().upgrades, usize::from(enabled));
        server.stop().await;
    }
}

#[tokio::test(start_paused = true)]
async fn helps_a_player_only_while_the_provider_may_ask() {
    let clock = StoppedClock::new();
    let provider = live_provider().await;
    let mut server = started(&Home::new(), &provider).await;
    clock.go_on().await;
    let profile = provider.state().last_profile.clone();
    let key = TestKey::new("T001");
    let login = OperatorIdentity::generate("player").public_key();
    let ask = |dialer: &mut Dialer, id: &str, generation: u64| {
        let side = key.credentials(&server.host, "whoever", login.clone(), 14_000);
        let expires_at = super::super::unix_millis() + 14_000;
        let (id, offer) = (id.repeat(16), dialer.offer("typ host"));
        let mut join = assisted_join(&server.host, &id, &offer, Some(login.clone()), &side, expires_at);
        join["instanceId"] = INSTANCE.into();
        join["generation"] = generation.into();
        join["keyId"] = profile["admissionKeyId"].clone();
        join["localUfrag"] = "assistedHost".into();
        join["localPassword"] = "h".repeat(32).into();
        provider.state().push(&join);
    };

    let mut dialer = Dialer::new(LOCAL).await;
    ask(&mut dialer, "ab", 1);
    eventually(&provider, |state| state.said.len() == 1).await;
    let said = provider.state().said[0].clone();
    assert_eq!((&said["kind"], &said["accepted"]), (&json!("assisted-join-result"), &json!(true)), "{said}");
    // The public address is not one of this machine, so the test connects past it
    let own = format!(" 127.0.0.1 {} ", server.port.number());
    let answer = said["answer"].as_str().unwrap().replace(&format!(" 8.8.8.8 {} ", server.port.number()), &own);
    let player = dialer.connect(&answer);
    let connection = timeout(PATIENCE, server.accepted.recv()).await.unwrap().unwrap();
    assert_eq!(connection.address(), player.address);

    // Five minutes after the last heartbeat the provider has no say anymore, had it not come sooner
    provider.state().refuse("heartbeat", u32::MAX, 503, json!({}), None);
    skip(Duration::from_secs(301)).await;
    ask(&mut Dialer::new(LOCAL).await, "ef", 1);
    eventually(&provider, |state| state.said.len() == 2).await;
    assert_eq!(provider.state().said[1]["accepted"], false);
    assert_eq!(server.logged.at(Level::WARN, "A player could not connect using an assisted join.").len(), 1);
    provider.state().refusals.clear();
    server.stop().await;
}

#[tokio::test(start_paused = true)]
async fn asks_again_before_the_right_to_help_ends() {
    let clock = StoppedClock::new();
    let provider = live_provider().await;
    let server = started(&Home::new(), &provider).await;
    let before = provider.state().heartbeats.len();
    // The right lasts 300 seconds, and a fifth of that is left for asking
    clock.pass(Duration::from_secs(239)).await;
    assert_eq!(provider.state().heartbeats.len(), before);
    clock.pass(Duration::from_secs(1)).await;
    eventually(&provider, |state| state.heartbeats.len() > before).await;
    server.stop().await;
}
