use std::time::Instant;

use base64::Engine;
use bedrock_protocol_rs::packet::{PlayerListAction, PlayerListPacket, PlayerListSkin};
use geyserite_protocol_java::data::component::{ProfileProperty, ResolvableProfile};
use geyserite_protocol_java::data::DataComponents;
use image::Rgba;
use parking_lot::Mutex;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::*;
use crate::config::CosmeticsConfig;
use crate::entity::PlayerEntity;
use crate::extras::testing::session_with;
use crate::skin::manager::{build_entry_from_cached_skin, has_cached_skin, request_and_handle_skin_and_cape};
use crate::skin::web::testing::{answer_skin, png};
use crate::skin::Textures;
use crate::translator::protocol::java::set_equipment::{
    ClientboundSetEquipmentPacket, EquipmentEntryJava, EquipmentSlotJava, ItemStackJava, JavaSetEquipmentTranslator,
};
use crate::translator::PacketTranslator;
use crate::util::player_list_utils::batch_send_player_list_add;

const RED: Rgba<u8> = Rgba([255, 0, 0, 255]);
const BLUE: Rgba<u8> = Rgba([0, 0, 255, 255]);
const GREY: [u8; 4] = [90, 90, 90, 255];

/// A website on this machine, which knows by the first part of the path what to do
struct Website {
    url: String,
    requests: Arc<Mutex<Vec<String>>>,
    /// Answers of `gate` wait for it
    gate: Arc<Semaphore>,
}

impl Website {
    async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let gate = Arc::new(Semaphore::new(0));
        let (site, seen, opened) = (url.clone(), requests.clone(), gate.clone());
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let (site, seen, opened) = (site.clone(), seen.clone(), opened.clone());
                tokio::spawn(async move {
                    let mut request = Vec::new();
                    while !request.ends_with(b"\r\n\r\n") {
                        if stream.read_buf(&mut request).await.unwrap_or(0) == 0 {
                            return;
                        }
                    }
                    let path = String::from_utf8(request).unwrap().split(' ').nth(1).unwrap().to_owned();
                    seen.lock().push(path.clone());
                    if path.starts_with("/gate/") {
                        let _ = opened.acquire().await;
                    }
                    // The client may have had enough by now
                    let _ = answer(&mut stream, &site, &path).await;
                });
            }
        });
        Self { url, requests, gate }
    }

    fn at(&self, path: &str) -> String {
        format!("{}/{path}", self.url)
    }

    fn requests(&self) -> Vec<String> {
        self.requests.lock().clone()
    }
}

async fn answer(stream: &mut tokio::net::TcpStream, site: &str, path: &str) -> std::io::Result<()> {
    let image = |width, height, color| png(&RgbaImage::from_pixel(width, height, color));
    let (status, body) = match path.split('/').nth(1).unwrap() {
        "cape" | "gate" => ("200 OK", image(64, 32, RED)),
        "ears" => ("200 OK", image(14, 7, BLUE)),
        "tall" => ("200 OK", image(64, 320, RED)),
        "giant" => ("200 OK", image(4096, 32, RED)),
        "broken" => ("200 OK", b"<html>We moved</html>".to_vec()),
        "half" => ("200 OK", image(64, 32, RED)[..40].to_vec()),
        "busy" => ("429 Too Many Requests", Vec::new()),
        "error" => ("500 Internal Server Error", image(64, 32, RED)),
        "moved" => {
            let answer = format!(
                "HTTP/1.1 301 Moved\r\nConnection: close\r\nLocation: {site}/cape/moved\r\nContent-Length: 0\r\n\r\n"
            );
            return stream.write_all(answer.as_bytes()).await;
        }
        "circle" => {
            let answer = format!(
                "HTTP/1.1 302 Found\r\nConnection: close\r\nLocation: {site}/circle\r\nContent-Length: 0\r\n\r\n"
            );
            return stream.write_all(answer.as_bytes()).await;
        }
        "endless" => {
            stream.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n").await?;
            loop {
                stream.write_all(&[0; 64 * 1024]).await?;
            }
        }
        "silent" => return std::future::pending().await,
        _ => ("404 Not Found", Vec::new()),
    };
    let head = format!("HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n", body.len());
    stream.write_all(head.as_bytes()).await?;
    stream.write_all(&body).await
}

async fn session(capes: &[String], ears: &[String]) -> Arc<GeyserSession> {
    let config = CosmeticsConfig { capes: true, ears: true, cape_urls: capes.to_vec(), ears_urls: ears.to_vec() };
    session_with(|extras| extras.cosmetics = config).await
}

fn player(session: &GeyserSession, name: &str) -> Avatar {
    player_with(session, name, &answer_skin(&format!("cosmetics of {name}"), GREY))
}

fn player_with(session: &GeyserSession, name: &str, textures: &str) -> Avatar {
    let textures = Textures::parse(textures).unwrap();
    let player = PlayerEntity::new(700, Uuid::new_v4(), Some(name.to_owned()), Some(Arc::new(textures)));
    let player = Arc::new(player);
    session.entity_cache().write().add_player_entity(player.clone());
    player.set_listed(true);
    Avatar::player(&player)
}

/// Someone who can wear something, as they are in the world as well
fn spawned(session: &GeyserSession, name: &str) -> Avatar {
    let avatar = player(session, name);
    let player = session.entity_cache().read().get_player_entity(&avatar.uuid).unwrap();
    player.set_entity_id(7);
    player.send_player(session);
    avatar
}

fn wear(session: &GeyserSession, head: Option<[u8; 4]>) {
    let item = head.map_or_else(ItemStackJava::empty, |color| {
        let textures = answer_skin(&format!("a head of {color:?}"), color);
        let mut data_components = DataComponents::new();
        data_components.set_profile(ResolvableProfile {
            name: Some("Head".to_owned()),
            uuid: Some(Uuid::from_u128(71)),
            properties: vec![ProfileProperty { name: "textures".to_owned(), value: textures, signature: None }],
            ..Default::default()
        });
        let head = session.item_mappings().get_by_identifier("minecraft:player_head").unwrap();
        ItemStackJava { item_id: head.java_id, count: 1, data_components }
    });
    let equipment = vec![EquipmentEntryJava { slot: EquipmentSlotJava::Helmet, item }];
    JavaSetEquipmentTranslator.translate(session, ClientboundSetEquipmentPacket { entity_id: 7, equipment });
}

/// The next times the client is told how a player looks
async fn shown<const TIMES: usize>(session: &GeyserSession) -> [PlayerListSkin; TIMES] {
    let start = Instant::now();
    let mut skins = Vec::new();
    while skins.len() < TIMES {
        assert!(start.elapsed() < Duration::from_secs(20), "it was shown {} times", skins.len());
        tokio::time::sleep(Duration::from_millis(10)).await;
        for packet in session.take_sent::<PlayerListPacket>() {
            let PlayerListAction::Add(entries) = packet.action else { panic!("nobody left") };
            skins.extend(entries.into_iter().map(|entry| entry.skin));
        }
    }
    skins.try_into().expect("nothing more was shown")
}

fn pixel(skin: &PlayerListSkin, x: usize, y: usize) -> [u8; 4] {
    let at = (y * skin.skin_width as usize + x) * 4;
    skin.skin_data[at..at + 4].try_into().unwrap()
}

#[tokio::test]
async fn capes_and_ears_come_after_the_skin_and_are_remembered() {
    let site = Website::start().await;
    let capes = [site.at("none/{username}.png"), site.at("cape/{full_uuid}"), site.at("cape/never asked")];
    let session = session(&capes, &[site.at("ears/{uuid}/ears")]).await;
    let avatar = player(&session, "Two_Ears");

    request_and_handle_skin_and_cape(&session, avatar.clone());
    let [first, second] = shown(&session).await;
    assert!(first.cape_data.is_empty() && first.geometry_data.contains("humanoid.custom"));
    assert_eq!(pixel(&first, 24, 0), GREY);

    assert_eq!((second.cape_width, second.cape_height), (64, 32));
    assert!(second.cape_data.as_chunks::<4>().0.iter().all(|pixel| *pixel == RED.0));
    assert!(second.skin_resource_patch.contains("geometry.humanoid.ears\""));
    assert!(second.geometry_data.contains("leftEar"));
    assert_eq!([(24, 0), (37, 6)].map(|(x, y)| pixel(&second, x, y)), [BLUE.0; 2]);
    assert_eq!([(23, 0), (38, 6), (37, 7)].map(|(x, y)| pixel(&second, x, y)), [GREY; 3]);
    assert_ne!(first.skin_id, second.skin_id, "the client would keep the first one");

    let uuid = avatar.uuid;
    let mut requests = site.requests();
    requests.sort();
    let expected = [format!("/cape/{uuid}"), format!("/ears/{}/ears", uuid.simple()), "/none/Two_Ears.png".to_owned()];
    assert_eq!(requests, expected);

    // From now on right away, also in the list
    assert!(has_cached_skin(&session, &avatar));
    let listed = build_entry_from_cached_skin(&session, &avatar);
    batch_send_player_list_add(&session, vec![listed]);
    let [again] = shown(&session).await;
    assert_eq!(again, second);
    request_and_handle_skin_and_cape(&session, avatar);
    let [again] = shown(&session).await;
    assert_eq!(again, second);
    assert_eq!(site.requests().len(), 3);
}

#[tokio::test]
async fn nobody_is_asked_unless_it_is_on() {
    let site = Website::start().await;
    let (capes, ears) = (vec![site.at("cape/{uuid}")], vec![site.at("ears/{uuid}")]);
    let config = CosmeticsConfig { cape_urls: capes, ears_urls: ears, ..CosmeticsConfig::default() };
    let session = session_with(|extras| extras.cosmetics = config).await;
    let avatar = player(&session, "JustASkin");

    request_and_handle_skin_and_cape(&session, avatar.clone());
    let [shown] = shown(&session).await;
    assert!(shown.cape_data.is_empty() && shown.skin_id.ends_with("cosmetics of JustASkin"));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(session.take_sent::<PlayerListPacket>().is_empty());
    assert!(has_cached_skin(&session, &avatar));
    assert!(site.requests().is_empty());
}

#[tokio::test]
async fn only_accounts_of_java_edition_are_looked_up() {
    let session = session(&["http://127.0.0.1:1/{username}".to_owned()], &[]).await;
    let is_asked =
        |uuid: Uuid, name: &str| Addresses::of(&session, &Avatar::other(uuid, name.to_owned(), 1, None)).is_some();
    let account = Uuid::new_v4();
    assert!(is_asked(account, "Notch") && is_asked(account, "a_name_as_long__"));
    // Without an account, from Bedrock Edition, and an NPC
    assert!(!is_asked(crate::auth::offline_uuid("Notch"), "Notch"));
    assert!(!is_asked(Uuid::from_u128(0x9_0000_0000_0001), "Notch"));
    assert!(["", "../admin", "a b", "a?b", "a_name_too_long__", "Jürgen"].iter().all(|name| !is_asked(account, name)));
}

#[tokio::test]
async fn whatever_a_website_answers_the_next_one_is_asked() {
    let site = Website::start().await;
    let bad = ["none", "error", "broken", "half", "tall", "giant", "circle", "moved", "endless"];
    let mut capes: Vec<String> = bad.iter().map(|kind| site.at(kind)).collect();
    // Nobody listens there
    capes.push("http://127.0.0.1:1/cape".to_owned());
    capes.push(site.at("cape/at last"));
    let session = session(&capes, &[site.at("broken/ears")]).await;

    request_and_handle_skin_and_cape(&session, player(&session, "BadLuck"));
    let [first, shown] = shown(&session).await;
    assert!(first.cape_data.is_empty());
    assert_eq!(shown.cape_data[..4], RED.0);
    assert!(shown.cape_id.ends_with("/cape/at last") && !shown.geometry_data.contains("leftEar"));
    let requests = site.requests();
    assert!(bad.iter().all(|kind| requests.contains(&format!("/{kind}"))), "{requests:?}");
}

#[tokio::test]
async fn a_website_that_never_answers_holds_up_nothing() {
    let site = Website::start().await;
    let session = session(&[site.at("silent/{uuid}"), site.at("cape/after silence")], &[]).await;
    // More than are asked at once
    let avatars: Vec<_> = (0..20).map(|index| player(&session, &format!("Waiting{index}"))).collect();
    let start = Instant::now();
    for avatar in &avatars {
        request_and_handle_skin_and_cape(&session, avatar.clone());
    }
    let mut shown = 0;
    while shown < avatars.len() {
        assert!(start.elapsed() < TIMEOUT, "only {shown} have a skin");
        shown += session.take_sent::<PlayerListPacket>().len();
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    // And who left isn't kept
    let weak = Arc::downgrade(&session);
    drop(session);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(weak.upgrade().is_none());
}

#[tokio::test]
async fn the_next_website_is_asked_after_a_timeout() {
    let site = Website::start().await;
    let session = session(&[site.at("silent"), site.at("cape/later")], &[]).await;
    request_and_handle_skin_and_cape(&session, player(&session, "Patient"));
    let [first, second] = shown(&session).await;
    assert!(first.cape_data.is_empty());
    assert_eq!(second.cape_data[..4], RED.0);
}

#[tokio::test]
async fn what_an_extension_or_a_head_changed_stays() {
    let site = Website::start().await;
    let session = session(&[site.at("cape/kept")], &[site.at("ears/kept")]).await;
    let avatar = player(&session, "Changed");
    let own = GameProfileData::from_textures(avatar.textures.as_deref()).unwrap();
    let skin = Skin::new(own.skin_url, GREY.repeat(64 * 64));
    let plain = SkinData::new(skin.clone(), Cape::empty(), SkinGeometry::wide());

    let dressed = request(&session, &avatar, &plain).await.unwrap();
    assert!(!dressed.cape.failed && dressed.geometry == SkinGeometry::ears(false));

    let own_cape = SkinData { cape: Cape::new("of an extension", "", BLUE.0.repeat(64 * 32)), ..plain.clone() };
    let dressed = request(&session, &avatar, &own_cape).await.unwrap();
    assert_eq!((dressed.cape, dressed.geometry), (own_cape.cape, SkinGeometry::ears(false)));

    let head = SkinData { geometry: SkinGeometry::wearing_custom_skull(), ..plain.clone() };
    let dressed = request(&session, &avatar, &head).await.unwrap();
    assert!(!dressed.cape.failed);
    assert_eq!((dressed.skin, dressed.geometry), (skin, SkinGeometry::wearing_custom_skull()));

    // Whoever puts on a head while a website is asked
    show(session.clone(), avatar.clone(), plain.clone(), |_| false).await;
    let [known] = shown(&session).await;
    assert!(!known.cape_data.is_empty());
    let late = self::session(&[site.at("cape/late")], &[]).await;
    show(late.clone(), avatar, plain, |_| false).await;
    let [only] = shown(&late).await;
    assert!(only.cape_data.is_empty());
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(late.take_sent::<PlayerListPacket>().is_empty());
}

#[tokio::test]
async fn deadmau5_has_ears_without_a_website() {
    let session = session(&[], &["http://127.0.0.1:1/ears".to_owned()]).await;
    let avatar = player(&session, "deadmau5");
    request_and_handle_skin_and_cape(&session, avatar);
    let [shown] = shown(&session).await;
    assert!(shown.geometry_data.contains("leftEar"));
    assert_eq!(pixel(&shown, 24, 0), GREY);
}

#[tokio::test]
async fn a_late_cape_never_replaces_a_head() {
    const GREEN: [u8; 4] = [0, 255, 0, 255];
    let site = Website::start().await;
    let session = session(&[site.at("gate/{uuid}")], &[]).await;
    let avatar = spawned(&session, "Changing");
    let looks = |skin: &PlayerListSkin| (pixel(skin, 8, 8), !skin.cape_data.is_empty());

    request_and_handle_skin_and_cape(&session, avatar);
    let [plain] = shown(&session).await;
    wear(&session, Some(BLUE.0));
    let [blue] = shown(&session).await;
    wear(&session, Some(GREEN));
    let [green] = shown(&session).await;
    assert_eq!([&plain, &blue, &green].map(looks), [(GREY, false), (BLUE.0, false), (GREEN, false)]);

    // Now all three get their cape, and only one of them is still right
    site.gate.add_permits(1);
    let [last] = shown(&session).await;
    assert_eq!(looks(&last), (GREEN, true));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(session.take_sent::<PlayerListPacket>().is_empty());

    // Without the head the cape is known by now
    wear(&session, None);
    let [own] = shown(&session).await;
    assert_eq!(looks(&own), (GREY, true));
}

#[tokio::test]
async fn a_cape_that_mojang_does_not_give_can_come_from_a_website() {
    let site = Website::start().await;
    let session = session(&[site.at("cape/{uuid}")], &[]).await;
    answer_skin("skin without its cape", GREY);
    let both = r#"{"textures":{"SKIN":{"url":"http://textures.minecraft.net/texture/skin without its cape"},
        "CAPE":{"url":"http://textures.minecraft.net/texture/no such cape"}}}"#;
    let textures = base64::engine::general_purpose::STANDARD.encode(both);
    let avatar = player_with(&session, "Unlucky", &textures);
    request_and_handle_skin_and_cape(&session, avatar.clone());
    let [first, second] = shown(&session).await;
    assert!(first.cape_data.is_empty());
    assert_eq!(second.cape_data[..4], RED.0);

    // The same once everything is known
    batch_send_player_list_add(&session, vec![build_entry_from_cached_skin(&session, &avatar)]);
    assert_eq!(shown(&session).await, [second]);
}

#[tokio::test]
async fn only_an_answer_counts_as_no_cape() {
    let site = Website::start().await;
    let kind = async |path: &str| match load_cape(site.at(path)).await {
        Answer::Found(_) => "found",
        Answer::Nothing => "nothing",
        Answer::Failed => "failed",
    };
    assert_eq!(kind("cape").await, "found");
    for path in ["none", "broken", "half", "tall", "giant", "endless", "moved"] {
        assert_eq!(kind(path).await, "nothing", "{path}");
    }
    for path in ["error", "busy", "silent"] {
        assert_eq!(kind(path).await, "failed", "{path}");
    }
    assert!(matches!(load_cape("http://127.0.0.1:1/cape".to_owned()).await, Answer::Failed), "nobody listens");
}

#[tokio::test(start_paused = true)]
async fn an_answer_counts_for_an_hour_and_a_failure_for_a_minute() {
    static ANSWERS: LazyLock<Answers<Cape>> = LazyLock::new(|| answers(1000, |_, _| 0));
    let [nothing, failed] = [Uuid::from_u128(1), Uuid::from_u128(2)];
    ANSWERS.get(nothing, async { Answer::Nothing }).await;
    ANSWERS.get(failed, async { Answer::Failed }).await;
    // Looking at the player again and again doesn't make it count for longer
    let mut known = Vec::new();
    for _ in 0..13 {
        tokio::time::advance(Duration::from_secs(5 * 60)).await;
        known.push(ANSWERS.loaded(&nothing).is_some());
    }
    assert_eq!(known, [vec![true; 11], vec![false; 2]].concat());

    ANSWERS.get(failed, async { Answer::Failed }).await;
    tokio::time::advance(Duration::from_secs(50)).await;
    assert!(ANSWERS.loaded(&failed).is_some());
    tokio::time::advance(Duration::from_secs(20)).await;
    assert!(ANSWERS.loaded(&failed).is_none());
}

#[tokio::test]
async fn thousands_without_a_cape_are_remembered() {
    let urls = CosmeticsConfig::default().cape_urls;
    static ANSWERS: LazyLock<Answers<Cape>> = LazyLock::new(|| answers(MAX_CAPES, |_, _| 0));
    let players: Vec<Vec<String>> =
        (0..2000).map(|index| urls.iter().map(|url| url.replace('{', &format!("{index}"))).collect()).collect();
    for urls in &players {
        assert!(first(&ANSWERS, urls, |_| async { Answer::Nothing }).await.is_none());
    }
    let known = players.iter().filter(|urls| matches!(first_loaded(&ANSWERS, urls), Some(None)));
    assert_eq!(known.count(), players.len());
}

#[tokio::test]
async fn downloads_have_limits() {
    let site = Website::start().await;
    let why = async |path: &str, timeout: Duration, may_lead_to: fn(IpAddr) -> bool| match download(
        &site.at(path),
        timeout,
        may_lead_to,
    )
    .await
    {
        Ok(_) => "nothing".to_owned(),
        Err(Failure::Lasting(why) | Failure::Passing(why)) => why.replace(&site.url, ""),
    };
    assert_eq!(why("endless", TIMEOUT * 3, is_public).await, "/endless has too much");
    assert_eq!(why("silent", Duration::from_millis(50), is_public).await, "/silent took too long");
    // Out of the internet and into this machine, or not
    assert_eq!(why("moved", TIMEOUT, is_public).await, "/moved leads to /cape/moved");
    assert!(!site.requests().contains(&"/cape/moved".to_owned()));
    assert_eq!(why("moved", TIMEOUT, |_| true).await, "nothing");
    assert_eq!(why("circle", TIMEOUT, |_| true).await, "/circle has too many redirects");
    assert_eq!(site.requests().iter().filter(|path| *path == "/circle").count(), MAX_REDIRECTS + 1);
}

#[test]
fn redirects_stay_on_the_internet_and_encrypted() {
    let may_follow = |from: &str, to: &str| may_follow(&from.parse().unwrap(), &to.parse().unwrap(), is_public);
    let (http, https) = ("http://capes.example/1", "https://capes.example/1");
    assert!(may_follow(http, http) && may_follow(http, https) && may_follow(https, "https://1.1.1.1/"));
    assert!(!may_follow(https, http) && !may_follow(https, "file:///etc/passwd"));
    // The last two are other ways to write 127.0.0.1
    for inside in
        ["10.1.2.3", "169.254.169.254", "100.64.0.1", "[::1]", "[fd00::1]", "[::ffff:127.0.0.1]", "2130706433"]
    {
        assert!(!may_follow(https, &format!("https://{inside}/")), "{inside}");
    }
}

#[tokio::test]
async fn a_name_does_not_lead_into_the_own_network() {
    let resolve =
        async |name: &str| PublicResolver.resolve(name.parse().unwrap()).await.map(Iterator::collect::<Vec<_>>);
    let error = resolve("localhost").await.unwrap_err().to_string();
    assert_eq!(error, "localhost is not on the internet");
    let public = resolve("1.1.1.1").await.unwrap();
    assert_eq!(public.iter().map(|address| address.ip().to_string()).collect::<Vec<_>>(), ["1.1.1.1"]);
}

#[tokio::test]
async fn only_a_few_answers_wait_to_be_decoded() {
    let site = Website::start().await;
    let turn = DECODING.acquire().await.unwrap();
    let loading: Vec<_> = (0..30).map(|index| tokio::spawn(load_cape(site.at(&format!("cape/{index}"))))).collect();
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(site.requests().len() <= 14, "{}", site.requests().len());
    drop(turn);
    for cape in futures::future::join_all(loading).await {
        assert!(matches!(cape.unwrap(), Answer::Found(_)));
    }
}

#[test]
fn capes_of_all_sizes_fit() {
    // The sizes of LabyMod, of OptiFine, and of a cape with 32 times the pixels
    for (width, height, scale) in [(22, 17, 1), (46, 22, 1), (92, 44, 2), (64, 32, 1), (2048, 1024, 32)] {
        let cape = RgbaImage::from_pixel(width, height, RED);
        let fitted = fit_cape(cape);
        assert_eq!(fitted.dimensions(), (64, 32));
        let (right, bottom) = (width / scale - 1, height / scale - 1);
        assert_eq!([fitted.get_pixel(0, 0), fitted.get_pixel(right, bottom)], [&RED; 2]);
        if (right, bottom) != (63, 31) {
            assert_eq!(fitted.get_pixel(63, 31).0[3], 0);
        }
    }
}

#[test]
fn both_shapes_with_ears_are_what_their_names_say() {
    for slim in [false, true] {
        let shape = SkinGeometry::ears(slim);
        let data: serde_json::Value = serde_json::from_str(shape.geometry_data()).unwrap();
        let name = data["minecraft:geometry"][0]["description"]["identifier"].as_str().unwrap();
        assert_eq!(shape.geometry_name(), format!("{{\"geometry\" :{{\"default\" :\"{name}\"}}}}"));
        assert_eq!(name.ends_with("Slim"), slim);
    }
}
