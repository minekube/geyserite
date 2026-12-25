use std::collections::BTreeSet;

use bedrock_protocol_rs::network::external_signaling::fake_provider::{FakeProvider, State, INSTANCE, TOKEN};
use bedrock_protocol_rs::network::IpRangeSet;
use serde_json::{json, Value};
use tempfile::TempDir;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use super::*;

const LOCAL: &str = "127.0.0.1:0";

/// The config with these settings for the service on this machine.
fn config(provider: &FakeProvider, nxs: &str, advanced: &str) -> GeyserConfig {
    let yaml = format!(
        "bedrock: {{ signaling: {{ mode: nxs, stun-discovery: false, nxs: {{ endpoint: '{}', {nxs} }} }} }}\n\
         advanced: {{ nxs: {{ connection-checks: false, {advanced} }} }}",
        provider.origin
    );
    serde_yaml::from_str(&yaml).unwrap()
}

/// This server while it uses the service.
struct Server {
    external: Arc<ExternalSignaling>,
    folder: TempDir,
    stop: oneshot::Sender<()>,
    running: JoinHandle<()>,
}

impl Server {
    fn start(config: &GeyserConfig) -> Self {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("token"), format!("{TOKEN}\n")).unwrap();
        let external = Arc::new(ExternalSignaling::new(folder.path().join("nethernet")));
        let settings = settings(config, folder.path(), Vec::new(), 40).unwrap();
        let port = Arc::new(WebRtcPort::bind(LOCAL.parse().unwrap(), IpRangeSet::default()).unwrap());
        let observe =
            || Observation { status: ListedStatus::new("Example".to_owned(), "world".to_owned(), 20, 0), players: 3 };
        let (stop, stopped) = oneshot::channel();
        let running = tokio::spawn({
            let external = external.clone();
            async move {
                let stopped = async {
                    let _ = stopped.await;
                };
                external.run(port, settings, observe, |_| unreachable!("nobody plays"), stopped).await;
            }
        });
        Self { external, folder, stop, running }
    }

    fn link_file(&self) -> PathBuf {
        self.folder.path().join("nethernet/operator-link.txt")
    }

    async fn stop(self) -> Arc<ExternalSignaling> {
        self.stop.send(()).unwrap();
        self.running.await.unwrap();
        self.external
    }
}

async fn eventually(what: &str, is_so: impl Fn() -> bool) {
    for _ in 0..1000 {
        if is_so() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("not after 20 seconds: {what}");
}

async fn registered(server: &Server) {
    let is_registered = || server.external.published().is_some_and(|published| published.instance_id.is_some());
    eventually("it is registered", is_registered).await;
}

#[tokio::test]
async fn registers_and_tells_how_this_server_is_doing() {
    let provider = FakeProvider::start().await;
    provider.state().has_operator_actions = true;
    let server = Server::start(&config(&provider, "token: 'file:token'", "location: { country: nl }"));
    registered(&server).await;
    assert_eq!(provider.state().authorization, Some(format!("Bearer {TOKEN}")));

    let external = server.external.clone();
    let published = external.published().unwrap();
    assert_eq!(published.instance_id.as_deref(), Some(INSTANCE));
    assert!(published.endpoints.is_some());
    let heartbeat = provider.state().last_heartbeat().to_string();
    assert!(heartbeat.contains(r#""name":"Example""#), "{heartbeat}");
    assert!(heartbeat.contains(&format!(r#""version":"{}""#, build_data::VERSION)), "{heartbeat}");
    assert!(heartbeat.contains(DEFAULT_BEDROCK_VERSION), "{heartbeat}");
    assert!(heartbeat.contains(r#""country":"NL""#), "{heartbeat}");

    // The link is for the operator alone
    eventually("the link is there", || server.link_file().exists()).await;
    let link = std::fs::read_to_string(server.link_file()).unwrap();
    assert!(link.starts_with("Claim this server.\nhttps://panel.example/claim/"), "{link}");

    // What the operator says beats what the server says about itself
    external.force_status(Some(ListedStatus::new("Forced".to_owned(), String::new(), 1, 2).unwrap()));
    let last = |provider: &FakeProvider| provider.state().last_heartbeat().to_string();
    eventually("the other name is there", || last(&provider).contains(r#""name":"Forced""#)).await;

    assert!(external.client().unwrap().refresh().await.is_ok());
    let external = server.stop().await;
    assert!(external.client().is_none() && external.published().is_none());
    assert_eq!(provider.state().last_heartbeat()["acceptingPlayers"], json!(false));
}

#[tokio::test]
async fn tells_what_the_game_made_of_players_only_while_it_runs() {
    let provider = FakeProvider::start().await;
    let server = Server::start(&config(&provider, "token: ''", ""));
    registered(&server).await;
    server.external.outcomes().player("ticket-1".into()).joined();
    assert_eq!(server.external.dropped_outcomes(), 0);
    let external = server.stop().await;
    external.outcomes().player("ticket-2".into()).joined();
    assert_eq!(external.dropped_outcomes(), 1);
}

#[tokio::test]
async fn a_refusal_ends_it() {
    let provider = FakeProvider::start().await;
    let server = Server::start(&config(&provider, "token: wrong", ""));
    server.running.await.unwrap();
    assert!(server.external.client().is_none());
    assert!(provider.state().heartbeats.is_empty());

    // It can only have one state, so another one with the same does not start
    let provider = FakeProvider::start().await;
    let config = config(&provider, "token: ''", "");
    let first = Server::start(&config);
    registered(&first).await;
    let second = ExternalSignaling::new(first.folder.path().join("nethernet"));
    let port = Arc::new(WebRtcPort::bind(LOCAL.parse().unwrap(), IpRangeSet::default()).unwrap());
    let settings = settings(&config, first.folder.path(), Vec::new(), 40).unwrap();
    let observe = || Observation { status: Err("nobody asks".to_owned()), players: 0 };
    second.run(port, settings, observe, |_| unreachable!("nobody plays"), std::future::pending()).await;
    assert!(second.client().is_none());
    first.stop().await;
}

#[tokio::test]
async fn stops_while_the_service_is_not_there() {
    let provider = FakeProvider::start().await;
    let refuse = |state: &mut State| state.refuse("register", u32::MAX, 503, json!({}), None);
    refuse(&mut provider.state());
    let server = Server::start(&config(&provider, "token: ''", ""));
    eventually("it tried", || provider.state().count("register") > 0).await;
    let stopping = server.stop();
    tokio::time::timeout(Duration::from_secs(10), stopping).await.expect("it waits for nobody");
}

/// Ported from: org/geysermc/geyser/network/bedrock/nethernet/signaling/provider/ProviderConfigurationTest.java
mod configuration {
    use super::*;

    fn read(yaml: &str) -> anyhow::Result<Settings> {
        settings(&serde_yaml::from_str(yaml).unwrap(), Path::new(""), Vec::new(), 40)
    }

    #[test]
    fn checks_connections_without_helping_them_until_configured() {
        let settings = read("{}").unwrap();
        assert_eq!(settings.endpoint, "https://agent.warden.cloud");
        assert!(settings.connection_checks && settings.stun_discovery);
        assert!(!settings.assisted_joins && !settings.deregister_on_shutdown);
        assert_eq!((&*settings.token, &*settings.label, settings.capacity), ("", "", 40));
        assert_eq!(settings.location, None);
        assert_eq!((&*settings.software.name, &*settings.software.version), (NAME, build_data::VERSION));
    }

    #[test]
    fn takes_every_setting() {
        let settings = read(
            "bedrock: { signaling: { stun-discovery: false, nxs: { endpoint: 'https://signal.example.net', token: \
             yaml-secret } } }\n\
             advanced: { nxs: { assisted-joins: true, connection-checks: false, deregister-on-shutdown: true } }",
        )
        .unwrap();
        assert_eq!((&*settings.endpoint, &*settings.token), ("https://signal.example.net", "yaml-secret"));
        assert!(settings.assisted_joins && settings.deregister_on_shutdown);
        assert!(!settings.connection_checks && !settings.stun_discovery);
    }

    #[test]
    fn a_token_file_that_is_missing_or_empty_is_no_wish_to_be_anonymous() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("empty"), "\n").unwrap();
        let refusal = |name: &str| {
            let yaml = format!("bedrock: {{ signaling: {{ nxs: {{ token: 'file:{name}' }} }} }}");
            let config: GeyserConfig = serde_yaml::from_str(&yaml).unwrap();
            settings(&config, folder.path(), Vec::new(), 40).err().unwrap().to_string()
        };
        assert_eq!(refusal("absent"), "nxs.token file must be readable and contain at most 16384 bytes");
        assert_eq!(refusal("empty"), "nxs.token must contain one non-empty bearer token");
    }

    #[test]
    fn reads_the_location() {
        let read = |location: &str| {
            read(&format!("advanced: {{ nxs: {{ location: {location} }} }}")).map(|settings| settings.location)
        };
        let location = |entries: &[(&str, &str)]| {
            let entries = entries.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect();
            Location::read(&entries).unwrap()
        };
        let amsterdam = [("country", "NL"), ("city", "Amsterdam"), ("latitude", "52.37"), ("longitude", "4.89")];
        assert_eq!(
            read("{country: nl, city: Amsterdam, latitude: '52.37', longitude: '4.89'}").unwrap(),
            location(&amsterdam)
        );
        assert_eq!(read("{country: ' gb '}").unwrap(), location(&[("country", "GB")]));
        for invalid in [
            "{country: ZZZ}",
            "{country: T1}",
            "{city: London}",
            "{latitude: '0'}",
            "{longitude: '0'}",
            "{latitude: '91', longitude: '0'}",
            "{latitude: '0', longitude: '181'}",
            "{latitude: 'NaN', longitude: '0'}",
            "{country: NL, extra: value}",
        ] {
            let refusal = read(invalid).unwrap_err().to_string();
            assert!(refusal.starts_with("advanced.nxs.location needs a two-letter country code"), "{refusal}");
        }
    }

    #[tokio::test]
    async fn names_every_version_a_login_is_accepted_with() {
        let provider = FakeProvider::start().await;
        let server = Server::start(&config(&provider, "token: ''", ""));
        registered(&server).await;
        let heartbeat = provider.state().last_heartbeat().clone();
        let accepted = find(&heartbeat, "accepted").expect("the versions").clone();
        let accepted: BTreeSet<i64> = accepted.as_array().unwrap().iter().map(|id| id.as_i64().unwrap()).collect();
        let supported: BTreeSet<i64> = SUPPORTED_PROTOCOLS.iter().map(|known| known.protocol.into()).collect();
        assert_eq!(accepted, supported);
        server.stop().await;
    }

    fn find<'a>(json: &'a Value, name: &str) -> Option<&'a Value> {
        let members = json.as_object()?;
        members.get(name).or_else(|| members.values().find_map(|member| find(member, name)))
    }

    #[test]
    fn the_operator_link_goes_to_a_file_only_this_user_reads() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("operator-link.txt");
        std::fs::write(&file, "an old one that everyone can read").unwrap();
        let action = OperatorAction {
            url: "https://panel.example.net/claim/secret".to_owned(),
            text: "Claim it.".to_owned(),
            expires_at: 1_800_000_000_000,
        };
        let message = store_operator_action(&file, Some(&action)).unwrap();
        assert_eq!(message, Some(format!("Claim it. The link is in {}.", file.display())));
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "Claim it.\nhttps://panel.example.net/claim/secret\nExpires 2027-01-15T08:00:00Z\n"
        );
        #[cfg(unix)]
        {
            let mode = std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&file).unwrap().permissions());
            assert_eq!(mode & 0o777, 0o600);
        }
        // Once the service offers none, as after a claim, the old link goes
        assert_eq!(store_operator_action(&file, None).unwrap(), None);
        assert!(!file.exists());
        assert_eq!(store_operator_action(&file, None).unwrap(), None);
    }
}
