//! Packets that can be read but make no sense must not break anything
//!
//! `GEYSERITE_FUZZ_ROUNDS` says how many packets each type gets, `GEYSERITE_FUZZ_SEED` which ones.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::{Arc, Once};
use std::time::Duration;

use bedrock_protocol_rs::codec::{codec, PacketRecipient};
use bedrock_protocol_rs::packet::{AuthPayload, AuthType, LoginPacket};
use bytes::Bytes;
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::{ProtocolState, MINECRAFT_CODEC};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use crate::network::handler::PacketHandler;
use crate::network::java_config_handler::JavaConfigHandler;
use crate::network::java_handler::JavaPacketHandler;
use crate::network::login_packet_handler::LoginPacketHandler;
use crate::network::DEFAULT_BEDROCK_PROTOCOL;
use crate::session::{event_loop, GeyserSession};

thread_local! {
    /// Where something panicked in this thread, if it wants to know
    static PANICS: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
}

fn record_panics() {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic| {
            let recorded = PANICS.with_borrow_mut(|panics| {
                panics.as_mut().map(|panics| panics.push(panic.to_string().replace('\n', " "))).is_some()
            });
            if !recorded {
                before(panic);
            }
        }));
    });
    PANICS.set(Some(Vec::new()));
}

fn setting(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|value| value.parse().ok()).unwrap_or(default)
}

/// Small numbers, the ends of numbers and types of NBT say something in most formats
fn byte(random: &mut StdRng) -> u8 {
    match random.gen_range(0..10) {
        0..=2 => random.gen_range(0..3),
        3..=5 => random.gen_range(0..16),
        6 => [0x7F, 0x80, 0x81, 0xFE, 0xFF][random.gen_range(0..5)],
        7 => random.gen_range(b'a'..=b'z'),
        _ => random.gen(),
    }
}

/// Packets of one type that can be read, made from those that could be read the furthest
fn readable(random: &mut StdRng, count: u64, read: impl Fn(&mut Bytes) -> bool) -> Vec<Bytes> {
    let mut found = Vec::new();
    let mut starts: Vec<Vec<u8>> = vec![Vec::new()];
    for _ in 0..count * 20 {
        let mut input = starts[random.gen_range(0..starts.len())].clone();
        if !input.is_empty() && random.gen() {
            let index = random.gen_range(0..input.len());
            input[index] = byte(random);
        }
        input.extend((0..random.gen_range(0..64)).map(|_| byte(random)).collect::<Vec<_>>());
        let mut rest = Bytes::from(input.clone());
        let whole = read(&mut rest);
        input.truncate(input.len() - rest.len());
        if whole {
            found.push(input.clone().into());
            if found.len() as u64 == count {
                break;
            }
        }
        if input.len() > starts.last().map_or(0, Vec::len) && input.len() < 1024 {
            starts.push(input);
            starts.drain(..starts.len().saturating_sub(32));
        }
    }
    found
}

/// How long this thread has worked. On a busy machine the clock would also count the time it had to wait.
fn worked() -> Duration {
    let mut time = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: it only writes to `time`
    let result = unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut time) };
    assert_eq!(result, 0);
    Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
}

/// Handles the packets of all types mixed. Returns where that panicked or took too long.
async fn handle_all(
    packets: Vec<(String, Bytes, i32)>,
    random: &mut StdRng,
    mut handle: impl AsyncFnMut(&Arc<GeyserSession>, i32, Bytes),
) -> BTreeMap<String, String> {
    let mut problems = BTreeMap::new();
    let mut handled = BTreeMap::<&str, usize>::new();
    let mut session = new_session().await;
    for round in 0..packets.len() {
        if session.is_closed() || round % 500 == 0 {
            session = new_session().await;
        }
        let (name, data, id) = &packets[random.gen_range(0..packets.len())];
        *handled.entry(name).or_default() += 1;
        let before = worked();
        handle(&session, *id, data.clone()).await;
        let time = worked() - before;
        if time > Duration::from_secs(1) {
            problems.insert(format!("{name} took {time:?}"), format!("{data:02x?}"));
        }
        for panic in PANICS.with_borrow_mut(|panics| panics.replace(Vec::new())).unwrap_or_default() {
            problems.entry(panic).or_insert_with(|| format!("{name} {data:02x?}"));
        }
    }
    eprintln!("{} packets of {} types handled", handled.values().sum::<usize>(), handled.len());
    problems
}

#[tokio::test]
async fn a_panic_is_found() {
    let packets = vec![("Broken".to_owned(), Bytes::new(), 0)];
    record_panics();
    let problems = handle_all(packets, &mut StdRng::seed_from_u64(1), async |session, _, _| {
        event_loop::translate(session, "Broken", || panic!("this is meant to happen"));
    })
    .await;
    PANICS.set(None);
    assert_eq!(problems.len(), 1);
}

async fn new_session() -> Arc<GeyserSession> {
    let session = GeyserSession::shared_for_test().await;
    session.set_logged_in(true);
    session.connect();
    session.set_spawned(true);
    session
}

fn assert_none(problems: BTreeMap<String, String>) {
    PANICS.set(None);
    let list: Vec<_> = problems.iter().map(|(problem, packet)| format!("{problem}\n    {packet}")).collect();
    assert!(list.is_empty(), "{} problems:\n{}", list.len(), list.join("\n"));
}

fn of_a_client(random: &mut StdRng) -> Vec<(String, Bytes, i32)> {
    let codec = codec(DEFAULT_BEDROCK_PROTOCOL).unwrap();
    let mut packets = Vec::new();
    // Not the packets of the login
    for definition in codec.definitions().filter(|it| it.recipient != PacketRecipient::Client && ![1, 193].contains(&it.id)) {
        let found = readable(random, setting("GEYSERITE_FUZZ_ROUNDS", 100), |data| {
            codec.try_decode(data, definition.id).is_ok()
        });
        packets.extend(found.into_iter().map(|data| (definition.name.to_owned(), data, definition.id as i32)));
    }
    packets
}

async fn handle_of_a_client(session: &Arc<GeyserSession>, id: i32, data: Bytes) {
    PacketHandler::new(session.clone()).handle_packet_raw(id as u32, data).await;
}

fn of_a_server(random: &mut StdRng, state: ProtocolState) -> Vec<(String, Bytes, i32)> {
    let registry = MINECRAFT_CODEC.get_registry(state).unwrap();
    let mut packets = Vec::new();
    for definition in (0..).map_while(|id| registry.get_clientbound_definition(id)) {
        let found = readable(random, setting("GEYSERITE_FUZZ_ROUNDS", 100), |data| {
            // The error that something is left comes after everything else was right
            let whole = data.clone();
            match definition.new_instance(data) {
                Ok(_) => true,
                Err(_) => definition.new_instance(&mut whole.slice(..whole.len() - data.len())).is_ok(),
            }
        });
        packets.extend(found.into_iter().map(|data| (definition.name().to_owned(), data, definition.id())));
    }
    packets
}

fn handle_of_a_server(session: &Arc<GeyserSession>, id: i32, data: Bytes) {
    event_loop::translate(session, "Nonsense", || {
        JavaPacketHandler::new(session.clone()).handle_packet(&RawPacket::new(id, data));
    });
}

#[tokio::test]
async fn nonsense_in_the_game() {
    let mut random = StdRng::seed_from_u64(setting("GEYSERITE_FUZZ_SEED", 1));
    let mut packets = of_a_client(&mut random);
    // The other ids of a server are negative
    packets.extend(of_a_server(&mut random, ProtocolState::Game).into_iter().map(|(name, data, id)| (name, data, !id)));
    record_panics();
    let problems = handle_all(packets, &mut random, async |session, id, data| {
        if id < 0 {
            handle_of_a_server(session, !id, data);
        } else {
            handle_of_a_client(session, id, data).await;
        }
    })
    .await;
    assert_none(problems);
}

#[tokio::test]
async fn nonsense_in_the_configuration() {
    let mut random = StdRng::seed_from_u64(setting("GEYSERITE_FUZZ_SEED", 1));
    let packets = of_a_server(&mut random, ProtocolState::Configuration);
    record_panics();
    let problems = handle_all(packets, &mut random, async |session, id, data| {
        event_loop::translate(session, "Nonsense", || {
            JavaConfigHandler::new(session.clone()).handle_packet(id, data);
        });
    })
    .await;
    assert_none(problems);
}

/// A login with one part of it replaced by something else
fn broken_login(random: &mut StdRng) -> LoginPacket {
    use base64::engine::{general_purpose::URL_SAFE_NO_PAD, Engine};

    const HEADER: &str = r#"{"alg":"ES384","x5u":"MHYwEAYHKoZIzj0CAQYFK4EEACIDYgAECRXueJeTDqNRRgJi"}"#;
    const CLAIMS: &str = r#"{"extraData":{"XUID":"1","displayName":"Ä","identity":"00000000-0000-0000-0000-000000000001"},
        "identityPublicKey":"MHYwEAYHKoZIzj0CAQYFK4EEACIDYgAECRXueJeTDqNRRgJi","exp":99999999999,"xid":"1","xname":"a","cpk":"b"}"#;
    const CLIENT: &str = r#"{"ServerAddress":"[::1]:19132","SkinData":"AAAA","SkinImageWidth":64,"DeviceOS":7,
        "AnimatedImageData":[{"Image":"AA==","Frames":1.0}],"PersonaPieces":[{"PieceId":"a"}],"LanguageCode":"en_US"}"#;
    let mut jwt = |payload: &str| {
        let parts = [HEADER, payload, "signature"].map(|part| {
            let mut part = part.as_bytes().to_vec();
            if random.gen_ratio(1, 3) {
                let start = random.gen_range(0..part.len());
                let end = random.gen_range(start..=part.len());
                let other = (0..random.gen_range(0..8)).map(|_| random.gen_range(b' '..=b'~')).collect::<Vec<_>>();
                part.splice(start..end, other);
            }
            URL_SAFE_NO_PAD.encode(part)
        });
        parts[..if random.gen_ratio(1, 20) { 2 } else { 3 }].join(".")
    };
    let (token, client_data) = (jwt(CLAIMS), jwt(CLIENT));
    let auth_type = [AuthType::Full, AuthType::SelfSigned, AuthType::Guest][random.gen_range(0..3)];
    let payload = if random.gen() && auth_type != AuthType::Full {
        AuthPayload::token(token, auth_type)
    } else {
        AuthPayload::certificate_chain(vec![token; [0, 1, 3, 4][random.gen_range(0..4)]], auth_type)
    };
    LoginPacket::with_auth_payload(DEFAULT_BEDROCK_PROTOCOL, payload, client_data)
}

#[tokio::test]
async fn nonsense_logins() {
    let mut random = StdRng::seed_from_u64(setting("GEYSERITE_FUZZ_SEED", 1));
    record_panics();
    for _ in 0..setting("GEYSERITE_FUZZ_ROUNDS", 100) * 5 {
        let login = broken_login(&mut random);
        let _ = crate::auth::parse_auth_payload(&login.auth_payload, login.client_data_jwt.clone());
        if let Ok(client_data) = crate::auth::parse_client_data(&login.client_data_jwt) {
            crate::skin::manager::handle_bedrock_skin(uuid::Uuid::from_u128(random.gen()), &client_data.skin);
            crate::network::JoinAddress::parse(&client_data.server_address, 19132);
        }
        let session = GeyserSession::shared_for_test().await;
        assert!(LoginPacketHandler::new(session.clone()).handle_login(login).await.is_none());
        assert!(session.is_closed());
    }
    let panics = PANICS.take().unwrap_or_default();
    assert!(panics.is_empty(), "{}", panics.join("\n"));
}
