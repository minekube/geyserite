use std::collections::HashMap;

use bedrock_protocol_rs::packet::{ModalFormRequestPacket, ModalFormResponsePacket, TextPacket};
use geyserite_api::{EventRegistrar, GeyserConnection};
use geyserite_protocol_java::packets::ClientboundAwardStatsPacket;
use parking_lot::Mutex;
use uuid::Uuid;

use super::*;
use crate::extension::command::extension_command;
use crate::extension::ExtensionDescription;
use crate::session::GeyserSession;
use crate::translator::protocol::java::JavaAwardStatsTranslator;
use crate::translator::PacketTranslator;

/// Someone that keeps every answer. With a UUID it is a player, but not one on this Geyser.
#[derive(Default)]
struct Source {
    player: Option<Uuid>,
    answers: Mutex<Vec<String>>,
}

impl CommandSource for Source {
    fn name(&self) -> String {
        "Tester".to_owned()
    }

    fn send_message(&self, message: &str) {
        self.answers.lock().push(message.to_owned());
    }

    fn is_console(&self) -> bool {
        self.player.is_none()
    }

    fn player_uuid(&self) -> Option<Uuid> {
        self.player
    }

    fn connection(&self) -> Option<Arc<dyn GeyserConnection>> {
        None
    }

    fn locale(&self) -> String {
        "en_us".to_owned()
    }

    fn has_permission(&self, _: &str) -> bool {
        unreachable!("only the registry knows who may do what")
    }
}

impl GeyserCommandSource for Source {}

fn player() -> Source {
    Source { player: Some(Uuid::from_u128(1)), ..Default::default() }
}

fn registry(extensions: &[Arc<dyn Extension>], events: &GeyserEventBus, folder: &Path) -> CommandRegistry {
    GeyserLocale::load("en_US").unwrap();
    let registry = CommandRegistry::new(Vec::new(), extensions, events, folder);
    registry.register_permissions(events);
    registry
}

fn answers(registry: &CommandRegistry, source: Source, input: &str) -> Vec<String> {
    let source = Arc::new(source);
    registry.run_command(&(source.clone() as Arc<dyn GeyserCommandSource>), input);
    let answers = source.answers.lock();
    answers.clone()
}

struct Warps;

impl Extension for Warps {
    fn description(&self) -> &ExtensionDescription {
        static DESCRIPTION: std::sync::OnceLock<ExtensionDescription> = std::sync::OnceLock::new();
        DESCRIPTION.get_or_init(|| ExtensionDescription::new("warps", "1.0.0", "Warps"))
    }

    fn enable(&self, _: &GeyserEventBus) -> anyhow::Result<()> {
        Ok(())
    }
}

#[test]
fn answers_the_console_when_it_is_wrong() {
    let folder = tempfile::tempdir().unwrap();
    let registry = registry(&[], &GeyserEventBus::new(), folder.path());
    let answer = |input| answers(&registry, Source::default(), input);

    assert_eq!(answer("say hi"), ["Unknown command! Try /geyser help for a list of commands."]);
    assert_eq!(answer("geyser list now"), ["Invalid command syntax. Correct syntax is: geyser list"]);
    assert_eq!(
        answer("geyser nethernet help"),
        ["Invalid command syntax. Correct syntax is: geyser nethernet action|advertised|diagnostics|stats|status"]
    );
    assert_eq!(
        answer("geyser connectiontest"),
        ["Invalid command syntax. Correct syntax is: geyser connectiontest <address>"]
    );
    assert_eq!(answer("geyser ping"), ["§cThat command can only be executed by a Bedrock player!"]);

    let unknown = &answer("geyser nothing")[0];
    assert!(unknown.starts_with("Invalid command syntax. Correct syntax is: geyser connectiontest|dump|"), "{unknown}");
    assert!(!unknown.contains("ping"), "the console can't use it: {unknown}");
}

#[test]
fn finds_commands_by_every_name() {
    let folder = tempfile::tempdir().unwrap();
    let registry = registry(&[], &GeyserEventBus::new(), folder.path());

    for input in ["geyser", "geyser help", "GEYSER Help", "geyser ?", "  geyser   help  "] {
        let help = answers(&registry, Source::default(), input);
        assert!(help[0].contains("Showing Help For: Geyser"), "{input}: {help:?}");
        assert!(help.iter().any(|line| line.contains("reload")), "{help:?}");
    }
    assert!(registry.has_root("geyser"));
    assert!(!registry.has_root("Geyser"), "that one goes to the Java server");
}

#[test]
fn every_command_has_a_description() {
    for command in defaults::all(&[Arc::new(Warps)]) {
        let description = GeyserLocale::get_player_locale_string(&command.description, "en_US", &[]);
        assert!(!description.is_empty() && !description.starts_with("geyser."), "{}: {description}", command.name);
    }
}

#[test]
fn players_get_only_what_they_may_use() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(
        folder.path().join("permissions.yml"),
        "default-permissions: [geyser.command.list, server.fly]\ndefault-denied-permissions: [server.stop]",
    )
    .unwrap();
    let registry = registry(&[], &GeyserEventBus::new(), folder.path());
    let player = player();
    for (permission, allowed) in [
        ("geyser.command.help", true),
        ("geyser.command.list", true),
        ("server.fly", true),
        ("", true),
        ("geyser.command.reload", false),
        ("geyser.command.stop", false),
        ("server.stop", false),
        ("server.unknown", false),
    ] {
        assert_eq!(registry.has_permission(&player, permission), allowed, "{permission}");
        assert!(registry.has_permission(&Source::default(), permission), "the console may do everything");
    }
    assert_eq!(answers(&registry, player, "geyser reload"), ["You do not have permission to execute that command!"]);
}

/// The way of `/geyser statistics` and the others that players enter.
#[tokio::test]
async fn players_run_commands_on_their_own_session() {
    let folder = tempfile::tempdir().unwrap();
    let registry = registry(&[], &GeyserEventBus::new(), folder.path());
    let session = Arc::new(GeyserSession::for_test().await);
    session.set_self_ref(&session);
    let run = |input| registry.run_command(&(session.clone() as Arc<dyn GeyserCommandSource>), input);

    assert!(!session.is_waiting_for_statistics());
    run("geyser statistics");
    assert!(session.is_waiting_for_statistics(), "the form opens with the answer of the Java server");

    let tooltips = session.advanced_tooltips();
    run("geyser tooltips");
    assert_ne!(session.advanced_tooltips(), tooltips);

    // Each command shows its form, closing the one before
    session.set_upstream_initialized(true);
    let shown = |command| {
        run(command);
        let mut forms = session.take_sent::<ModalFormRequestPacket>();
        assert_eq!(forms.len(), 1, "{command}");
        forms.remove(0)
    };
    let settings = shown("geyser settings");
    assert!(settings.form_data.contains("custom_form"), "{}", settings.form_data);
    let advancements = shown("geyser advancements");
    assert!(advancements.form_data.contains("\"form\""), "{}", advancements.form_data);

    JavaAwardStatsTranslator.translate(&session, ClientboundAwardStatsPacket { statistics: HashMap::new() });
    assert!(!session.is_waiting_for_statistics());
    let statistics = session.take_sent::<ModalFormRequestPacket>().remove(0);
    assert!(session.has_form_open());
    let answer = |form_id, data: &str| ModalFormResponsePacket {
        form_id,
        form_data: Some(data.to_owned()),
        ..Default::default()
    };
    session.form_cache().handle_response(&session, &answer(statistics.form_id, "0"));
    let general = session.take_sent::<ModalFormRequestPacket>();
    assert_eq!(general.len(), 1, "the first button opens the general statistics");

    // Nobody changes game rules unless the server's owner allows it
    run("geyser gamerules");
    assert!(!session.game_rule_handler().is_open());
    session.take_sent::<TextPacket>();
    std::fs::write(folder.path().join("permissions.yml"), "default-permissions:\n  - geyser.command.gamerules\n")
        .unwrap();
    let registry = tests::registry(&[], &GeyserEventBus::new(), folder.path());
    registry.run_command(&(session.clone() as Arc<dyn GeyserCommandSource>), "geyser gamerules");
    assert!(session.game_rule_handler().is_open());

    run("geyser tooltips");
    let messages: Vec<String> = session.take_sent::<TextPacket>().into_iter().map(|packet| packet.message).collect();
    assert_eq!(messages.len(), 1, "only the tooltips tell something: {messages:?}");
}

#[test]
fn writes_the_permissions_file_once() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("permissions.yml");
    registry(&[], &GeyserEventBus::new(), folder.path());
    assert!(std::fs::read_to_string(&file).unwrap().contains("default-denied-permissions:"));

    std::fs::write(&file, "# nothing").unwrap();
    let registry = registry(&[], &GeyserEventBus::new(), folder.path());
    assert!(registry.has_permission(&player(), "geyser.command.help"));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "# nothing");
}

#[test]
fn suggests_what_can_follow() {
    let folder = tempfile::tempdir().unwrap();
    let registry = registry(&[], &GeyserEventBus::new(), folder.path());
    let console = Source::default();

    assert_eq!(registry.suggestions(&console, "ge"), ["geyser"]);
    assert_eq!(registry.suggestions(&console, "geyser re"), ["reload"]);
    assert_eq!(registry.suggestions(&console, "geyser nethernet STAT"), ["stats", "status"]);
    assert!(registry.suggestions(&console, "geyser ").contains(&"version".to_owned()));
    assert!(registry.suggestions(&console, "say ").is_empty());
    assert!(registry.suggestions(&player(), "geyser re").is_empty());
}

#[test]
fn extensions_add_commands() {
    let folder = tempfile::tempdir().unwrap();
    let events = GeyserEventBus::new();
    let warped = Arc::new(Mutex::new(Vec::new()));
    let targets = warped.clone();
    events.subscribe(move |event: &mut GeyserDefineCommandsEvent| {
        let targets = targets.clone();
        event.register(extension_command(
            &Warps,
            "go",
            "Goes there",
            "warps.go",
            Some(TriState::True),
            move |context| {
                targets.lock().push(context.argument.to_owned());
            },
        ));
        event.register(extension_command(&Warps, "crash", "Crashes", "", None, |_| panic!("on purpose")));
    });
    let registry = registry(&[Arc::new(Warps)], &events, folder.path());

    assert!(answers(&registry, player(), "warps go to the end").is_empty());
    assert_eq!(*warped.lock(), ["to the end"]);
    assert_eq!(registry.description("warps", "en_us"), "The main command for the Warps Geyser extension");
    let help = answers(&registry, Source::default(), "warps help");
    assert!(help.iter().any(|line| line.contains("go") && line.contains("Goes there")), "{help:?}");
    assert_eq!(answers(&registry, Source::default(), "warps crash").len(), 1, "it says that it failed");
}

#[test]
fn clients_see_the_commands_they_may_use() {
    let folder = tempfile::tempdir().unwrap();
    let registry = registry(&[], &GeyserEventBus::new(), folder.path());
    let exported = |source: &Source, known: &[&str]| {
        let mut commands = Vec::new();
        registry.export(source, &mut commands, &mut known.iter().map(|name| (*name).to_owned()).collect());
        commands
    };

    let all = exported(&Source::default(), &[]);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].name, "geyser");
    assert_eq!(all[0].description, "", "the client gets none, as in Java");
    let first_names = |command: &CommandData| -> Vec<String> {
        command.overloads.iter().map(|overload| overload.parameters[0].name.clone()).collect()
    };
    assert!(first_names(&all[0]).is_sorted());
    assert_eq!(first_names(&all[0]).iter().filter(|name| *name == "nethernet").count(), 5);

    let some = exported(&player(), &[]);
    assert!(first_names(&some[0]).contains(&"help".to_owned()));
    assert!(!first_names(&some[0]).contains(&"reload".to_owned()));
    assert!(exported(&player(), &["geyser"]).is_empty(), "the Java server has a command with that name");
}
