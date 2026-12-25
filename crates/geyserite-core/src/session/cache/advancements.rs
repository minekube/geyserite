//! The advancements of the player and the forms that show them
//!
//! Ported from: org/geysermc/geyser/session/cache/AdvancementsCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/AdvancementsCache.java

use std::borrow::Borrow;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, LazyLock};

use geyserite_protocol_java::packets::{
    ClientboundUpdateAdvancementsPacket, ServerboundSeenAdvancementsPacket,
};
use geyserite_protocol_java::MinecraftPacket;
use indexmap::IndexSet;
use parking_lot::Mutex;

use crate::level::GeyserAdvancement;
use crate::session::form::Form;
use crate::session::GeyserSession;
use crate::text::{chat_color, GeyserLocale, MinecraftLocale};
use crate::translator::text::convert_message;
use crate::util::interner::Interner;

/// Everybody on a server has the same advancements, and many have made the same progress
static ADVANCEMENTS: LazyLock<Interner<GeyserAdvancement>> = LazyLock::new(Interner::default);
static PROGRESS: LazyLock<Interner<Progress>> = LazyLock::new(Interner::default);

/// See [`Interner::clean`]
pub(crate) fn clean_shared() {
    ADVANCEMENTS.clean();
    PROGRESS.clean();
}

/// The criteria that a player met for an advancement
#[derive(PartialEq, Eq, Hash)]
struct Progress {
    id: String,
    met: Vec<String>,
}

trait HasId {
    fn id(&self) -> &str;
}

impl HasId for GeyserAdvancement {
    fn id(&self) -> &str {
        &self.id
    }
}

impl HasId for Progress {
    fn id(&self) -> &str {
        &self.id
    }
}

/// Is found by its id in a set
struct ById<T>(Arc<T>);

impl<T: HasId> Hash for ById<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.id().hash(state);
    }
}

impl<T: HasId> PartialEq for ById<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0.id() == other.0.id()
    }
}

impl<T: HasId> Eq for ById<T> {}

impl<T: HasId> Borrow<str> for ById<T> {
    fn borrow(&self) -> &str {
        self.0.id()
    }
}

#[derive(Default)]
pub struct AdvancementsCache(Mutex<Advancements>);

#[derive(Default)]
struct Advancements {
    /// In the order of the server, so that the lists don't change from one form to the next
    stored: IndexSet<ById<GeyserAdvancement>>,
    /// The progress of the player, for each advancement with any
    progress: HashSet<ById<Progress>>,
    /// The category that the player looked at last
    category: Option<String>,
    form_open: bool,
}

impl AdvancementsCache {
    /// Returns the advancements that the player just got.
    pub fn update(&self, packet: ClientboundUpdateAdvancementsPacket) -> Vec<Arc<GeyserAdvancement>> {
        let mut cache = self.0.lock();
        if packet.reset {
            cache.stored.clear();
            cache.progress.clear();
        }
        for removed in &packet.removed {
            cache.stored.shift_remove(removed.as_str());
        }

        let mut changed = Vec::new();
        for (id, criteria) in packet.progress {
            let met = criteria.into_iter().filter(|criterion| criterion.achieved.is_some());
            let met: Vec<_> = met.map(|criterion| criterion.criterion).collect();
            if met.is_empty() {
                cache.progress.remove(id.as_str());
            } else {
                cache.progress.replace(ById(PROGRESS.intern(Progress { id: id.clone(), met })));
            }
            changed.push(id);
        }

        // The server decides which advancements the player should see: a hidden one is only sent
        // once it is completed. Old servers send them all, the forms leave those out.
        for advancement in packet.advancements {
            let id = advancement.id.clone();
            match GeyserAdvancement::from(advancement) {
                Some(advancement) => _ = cache.stored.replace(ById(ADVANCEMENTS.intern(advancement))),
                None => _ = cache.stored.shift_remove(id.as_str()),
            }
        }
        if packet.reset {
            // Most of them come at once and none later
            cache.stored.shrink_to_fit();
            cache.progress.shrink_to_fit();
        }

        // After a reset these are the advancements that the player already had
        if packet.reset {
            return Vec::new();
        }
        let changed = changed.iter().filter_map(|id| cache.advancement(id));
        changed.filter(|advancement| cache.is_earned(advancement)).cloned().collect()
    }

    /// The server opens another category.
    pub fn select_category(&self, session: &GeyserSession, category: Option<String>) {
        let form_open = {
            let mut cache = self.0.lock();
            if cache.category == category {
                return;
            }
            cache.category = category;
            cache.form_open
        };
        if form_open {
            session.close_form();
            self.show(session);
            self.0.lock().form_open = true;
        }
    }

    /// Shows what the player looked at last.
    pub fn show(&self, session: &GeyserSession) {
        // The server may have removed the category since then
        let has_category = {
            let cache = self.0.lock();
            cache.category.as_ref().is_some_and(|category| cache.advancement(category).is_some())
        };
        if has_category {
            self.show_category(session);
        } else {
            self.show_categories(session);
        }
    }

    fn show_categories(&self, session: &GeyserSession) {
        let locale = session.locale();
        let (ids, titles): (Vec<_>, Vec<_>) = {
            let mut cache = self.0.lock();
            cache.form_open = true;
            let categories = cache.advancements().filter(|advancement| {
                advancement.parent_id.is_none() && cache.is_visible(advancement)
            });
            categories
                .map(|category| {
                    let title = convert_message(&category.title, &locale);
                    (category.id.clone(), title)
                })
                .unzip()
        };

        let title = MinecraftLocale::get_locale_string("gui.advancements", &locale);
        let content = if ids.is_empty() {
            MinecraftLocale::get_locale_string("advancements.empty", &locale)
        } else {
            String::new()
        };
        let form = titles.iter().fold(Form::simple(&title).content(&content), |form, title| form.button(title));
        session.send_form(form.on_button(move |session, button| {
            let cache = session.advancements_cache();
            let Some(button) = button else {
                cache.0.lock().form_open = false;
                return;
            };
            seen_advancements(session, ServerboundSeenAdvancementsPacket::OpenedTab(ids[button].clone()));
            cache.0.lock().category = Some(ids[button].clone());
            cache.show_category(session);
        }));
    }

    fn show_category(&self, session: &GeyserSession) {
        let locale = session.locale();
        let (title, content, ids, titles) = {
            let cache = self.0.lock();
            let category = cache.category.as_ref().and_then(|category| cache.advancement(category));
            let Some(category) = category else { return };

            let listed = cache.advancements().filter(|advancement| {
                advancement.parent_id.is_some()
                    && cache.is_visible(advancement)
                    && advancement.root_id(cache.stored.len(), |id| cache.advancement(id)) == category.id
            });
            let (ids, titles): (Vec<_>, Vec<_>) = listed
                .map(|advancement| {
                    let earned = cache.is_earned(advancement);
                    let color = if earned { advancement.display_color() } else { "" };
                    let title = convert_message(&advancement.title, &locale);
                    (advancement.id.clone(), format!("{color}{title}\n"))
                })
                .unzip();
            (
                convert_message(&category.title, &locale),
                convert_message(&category.description, &locale),
                ids,
                titles,
            )
        };
        let form = titles.iter().fold(Form::simple(&title).content(&content), |form, title| form.button(title));
        session.send_form(form.button(&back(&locale)).on_button(move |session, button| {
            let cache = session.advancements_cache();
            match button.map(|button| ids.get(button)) {
                Some(Some(advancement)) => cache.show_advancement(session, advancement),
                Some(None) => {
                    cache.show_categories(session);
                    cache.0.lock().category = None;
                    seen_advancements(session, ServerboundSeenAdvancementsPacket::ClosedScreen);
                }
                // The category stays, the player sees it again the next time like in Java
                None => cache.closed(session),
            }
        }));
    }

    /// Shows an advancement like this:
    ///
    /// ```text
    /// Stone Age
    ///
    /// Mine stone with your new pickaxe
    ///
    /// Earned: Yes
    /// Progress: 1/4
    /// Parent advancement: Minecraft
    /// ```
    ///
    /// The progress is only there with more than one requirement, the parent only if it isn't the
    /// category.
    fn show_advancement(&self, session: &GeyserSession, id: &str) {
        let locale = session.locale();
        let geyser_text = |key: &str, argument: &str| {
            GeyserLocale::get_player_locale_string(key, &locale, &[argument])
        };
        let (title, content) = {
            let cache = self.0.lock();
            let Some(advancement) = cache.advancement(id) else { return };

            let color = if advancement.is_challenge() { chat_color::DARK_PURPLE } else { chat_color::GREEN };
            let description = convert_message(&advancement.description, &locale);
            let earned = if cache.is_earned(advancement) { "gui.yes" } else { "gui.no" };
            let earned = MinecraftLocale::get_locale_string(earned, &locale);
            let earned = geyser_text("geyser.advancements.earned", &earned);
            let mut content = format!("{color}{description}\n\n§f{earned}\n");

            let requirements = advancement.requirements.len();
            if requirements > 1 {
                let progress = MinecraftLocale::get_locale_string("advancements.progress", &locale)
                    .replacen("%s", &cache.progress(advancement).to_string(), 1)
                    .replacen("%s", &requirements.to_string(), 1);
                content += &geyser_text("geyser.advancements.progress", &progress);
                content.push('\n');
            }

            if advancement.parent_id != cache.category {
                let parent = advancement.parent_id.as_ref().and_then(|parent| cache.advancement(parent));
                if let Some(parent) = parent {
                    let parent = convert_message(&parent.title, &locale);
                    content += &geyser_text("geyser.advancements.parentid", &parent);
                }
            }
            (convert_message(&advancement.title, &locale), content)
        };

        let form = Form::simple(&title).content(&content).button(&back(&locale));
        session.send_form(form.on_button(|session, button| {
            let cache = session.advancements_cache();
            match button {
                Some(_) => cache.show_category(session),
                None => cache.closed(session),
            }
        }));
    }

    fn closed(&self, session: &GeyserSession) {
        self.0.lock().form_open = false;
        seen_advancements(session, ServerboundSeenAdvancementsPacket::ClosedScreen);
    }
}

impl Advancements {
    fn advancement(&self, id: &str) -> Option<&Arc<GeyserAdvancement>> {
        self.stored.get(id).map(|ById(advancement)| advancement)
    }

    fn advancements(&self) -> impl Iterator<Item = &Arc<GeyserAdvancement>> {
        self.stored.iter().map(|ById(advancement)| advancement)
    }

    fn is_visible(&self, advancement: &GeyserAdvancement) -> bool {
        self.is_earned(advancement) || !advancement.is_hidden()
    }

    fn is_earned(&self, advancement: &GeyserAdvancement) -> bool {
        let requirements = advancement.requirements.len();
        requirements > 0 && self.progress(advancement) >= requirements
    }

    fn progress(&self, advancement: &GeyserAdvancement) -> usize {
        let Some(ById(progress)) = self.progress.get(advancement.id.as_str()) else { return 0 };
        advancement.requirements.iter().flatten().filter(|criterion| progress.met.contains(criterion)).count()
    }
}

fn back(locale: &str) -> String {
    MinecraftLocale::get_locale_string("gui.back", locale)
}

fn seen_advancements(session: &GeyserSession, packet: ServerboundSeenAdvancementsPacket) {
    session.send_java(ServerboundSeenAdvancementsPacket::PACKET_ID, |buf| packet.serialize(buf));
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::{
        ClientboundCloseFormPacket, ModalFormRequestPacket, ModalFormResponsePacket,
        ToastRequestPacket,
    };
    use geyserite_protocol_java::data::{DataComponents, ItemStackTemplate};
    use geyserite_protocol_java::packets::{
        AdvancementData, AdvancementDisplayDataProto, ClientboundSelectAdvancementsTabPacket,
        CriterionProgress,
    };
    use serde_json::Value;
    use serial_test::serial;

    use super::*;
    use crate::translator::protocol::bedrock::BedrockModalFormResponseTranslator;
    use crate::translator::protocol::java::{
        JavaSelectAdvancementsTabTranslator, JavaUpdateAdvancementsTranslator,
    };
    use crate::translator::PacketTranslator;

    const TOAST: i32 = 0x2;
    const HIDDEN: i32 = 0x4;

    fn advancement(id: &str, parent: Option<&str>, frame_type: i32, flags: i32) -> AdvancementData {
        AdvancementData {
            id: id.to_string(),
            parent: parent.map(str::to_string),
            display: Some(AdvancementDisplayDataProto {
                title: format!(r#"{{"text":"{id}"}}"#),
                description: format!(r#"{{"text":"about {id}"}}"#),
                icon: ItemStackTemplate { item_id: 1, count: 1, data_components: DataComponents::new() },
                frame_type,
                flags,
                background: None,
            }),
            x: 0.0,
            y: 0.0,
            requirements: vec![vec!["a".to_string()], vec!["b".to_string()]],
            sends_telemetry: false,
        }
    }

    fn progress(id: &str, met: &[&str]) -> (String, Vec<CriterionProgress>) {
        let criteria = ["a", "b"].map(|criterion| CriterionProgress {
            criterion: criterion.to_string(),
            achieved: met.contains(&criterion).then_some(1),
        });
        (id.to_string(), criteria.to_vec())
    }

    fn send(
        session: &GeyserSession,
        reset: bool,
        advancements: Vec<AdvancementData>,
        progress: Vec<(String, Vec<CriterionProgress>)>,
    ) {
        let packet = ClientboundUpdateAdvancementsPacket {
            reset,
            advancements,
            removed: Vec::new(),
            progress,
            show_advancements: true,
        };
        JavaUpdateAdvancementsTranslator.translate(session, packet);
    }

    /// The id, title, content and buttons of the form that was just sent
    fn form(session: &GeyserSession) -> (u32, String, String, Vec<String>) {
        let packet = session.take_sent::<ModalFormRequestPacket>().pop().expect("a form");
        let form: Value = serde_json::from_str(&packet.form_data).unwrap();
        let text = |value: &Value| value.as_str().unwrap().replace("§r", "");
        let buttons = form["buttons"].as_array().unwrap().iter().map(|button| text(&button["text"]));
        (packet.form_id, text(&form["title"]), text(&form["content"]), buttons.collect())
    }

    fn respond(session: &GeyserSession, form_id: u32, button: Option<usize>) {
        let packet = ModalFormResponsePacket {
            form_id,
            form_data: button.map(|button| button.to_string()),
            cancel_reason: None,
        };
        BedrockModalFormResponseTranslator.translate(session, packet);
    }

    fn seen(session: &GeyserSession) -> Vec<Vec<u8>> {
        let sent = std::mem::take(&mut *session.sent_java_packets.lock());
        let seen = sent.into_iter().filter(|(id, _)| *id == ServerboundSeenAdvancementsPacket::PACKET_ID);
        seen.map(|(_, bytes)| bytes.to_vec()).collect()
    }

    async fn session() -> Arc<GeyserSession> {
        let session = Arc::new(GeyserSession::for_test().await);
        session.set_self_ref(&session);
        session.set_upstream_initialized(true);
        session
    }

    #[tokio::test]
    async fn the_forms_lead_from_the_categories_to_an_advancement_and_back() {
        let session = session().await;
        session.advancements_cache().show(&session);
        let (id, title, content, buttons) = form(&session);
        assert_eq!((title.as_str(), content.as_str()), ("gui.advancements", "advancements.empty"));
        assert!(buttons.is_empty());
        respond(&session, id, None);

        send(
            &session,
            true,
            vec![
                advancement("story", None, 0, 0),
                advancement("secret", None, 0, HIDDEN),
                advancement("done secret", None, 0, HIDDEN),
                advancement("stone", Some("story"), 0, 0),
                advancement("iron", Some("stone"), 1, 0),
                advancement("lost", Some("gone"), 0, 0),
            ],
            vec![progress("done secret", &["a", "b"]), progress("iron", &["a", "b"]), progress("stone", &["b"])],
        );
        session.advancements_cache().show(&session);
        let (id, _, content, buttons) = form(&session);
        assert_eq!((content.as_str(), buttons), ("", vec!["story".to_string(), "done secret".to_string()]));

        respond(&session, id, Some(0));
        assert_eq!(seen(&session), [b"\x00\x05story".to_vec()]);
        let (id, title, content, buttons) = form(&session);
        assert_eq!((title.as_str(), content.as_str()), ("story", "about story"));
        assert_eq!(buttons, ["stone\n", "§diron\n", "gui.back"]);

        respond(&session, id, Some(1));
        let (id, title, content, buttons) = form(&session);
        assert_eq!((title.as_str(), buttons), ("iron", vec!["gui.back".to_string()]));
        assert!(content.starts_with("§5about iron\n\n§f"), "{content}");
        assert!(content.contains("gui.yes"), "{content}");
        // The parent isn't the category, so it is there too
        assert!(content.contains("advancements.progress") && content.ends_with("stone"), "{content}");

        respond(&session, id, Some(0));
        let (id, ..) = form(&session);
        respond(&session, id, Some(0));
        let (id, _, content, _) = form(&session);
        assert!(content.starts_with("§aabout stone") && content.contains("gui.no"), "{content}");
        assert!(!content.contains("story"), "{content}");

        // Closing keeps the category for the next time
        respond(&session, id, None);
        assert_eq!(seen(&session), [vec![1]]);
        session.advancements_cache().show(&session);
        let (id, title, ..) = form(&session);
        assert_eq!(title, "story");

        respond(&session, id, Some(2));
        assert_eq!(seen(&session), [vec![1]]);
        let (id, title, ..) = form(&session);
        assert_eq!(title, "gui.advancements");
        respond(&session, id, None);
        session.advancements_cache().show(&session);
        assert_eq!(form(&session).1, "gui.advancements");
    }

    #[tokio::test]
    #[serial]
    async fn the_forms_are_in_the_language_of_the_player() {
        let translations = r#"{"title.stone":"Steinzeit","gui.back":"Zurück"}"#;
        MinecraftLocale::load_locale_from_string("xx_advancements", translations).unwrap();
        let session = session().await;
        session.set_language_for_test("xx_advancements");
        let mut stone = advancement("stone", Some("story"), 0, 0);
        stone.display.as_mut().unwrap().title = r#"{"translate":"title.stone"}"#.to_string();
        send(&session, true, vec![advancement("story", None, 0, 0), stone], vec![]);
        session.advancements_cache().show(&session);
        let (id, ..) = form(&session);
        respond(&session, id, Some(0));
        let (id, _, _, buttons) = form(&session);
        assert_eq!(buttons, ["Steinzeit\n", "Zurück"]);
        respond(&session, id, Some(0));
        let (_, title, _, buttons) = form(&session);
        assert_eq!((title.as_str(), buttons), ("Steinzeit", vec!["Zurück".to_string()]));
    }

    #[tokio::test]
    async fn the_server_switches_the_category_of_an_open_form() {
        let session = session().await;
        let select = |tab: &str| {
            let packet = ClientboundSelectAdvancementsTabPacket { tab_id: Some(tab.to_string()) };
            JavaSelectAdvancementsTabTranslator.translate(&session, packet);
        };
        send(&session, true, vec![advancement("story", None, 0, 0), advancement("end", None, 0, 0)], vec![]);
        select("end");
        assert!(session.take_sent::<ModalFormRequestPacket>().is_empty());

        // A category that is gone by now leads to the menu
        send(&session, true, vec![advancement("story", None, 0, 0)], vec![]);
        session.advancements_cache().show(&session);
        assert_eq!(form(&session).1, "gui.advancements");
        select("story");
        assert_eq!(session.take_sent::<ClientboundCloseFormPacket>().len(), 1);
        let (id, title, ..) = form(&session);
        assert_eq!(title, "story");
        assert!(session.form_cache().has_form_open());
        respond(&session, id, None);
        assert!(!session.form_cache().has_form_open());
    }

    #[tokio::test]
    async fn players_share_equal_advancements() {
        let (one, other) = (session().await, session().await);
        for (session, title) in [(&one, "Stone Age"), (&other, "Steinzeit")] {
            let mut stone = advancement("shared stone", Some("shared"), 0, 0);
            stone.display.as_mut().unwrap().title = format!(r#"{{"text":"{title}"}}"#);
            let progress = vec![progress("shared", &["a"]), progress("shared stone", &[])];
            send(session, true, vec![advancement("shared", None, 0, 0), stone], progress);
        }
        let advancement = |session: &GeyserSession, id| session.advancements_cache().0.lock().advancement(id).cloned().unwrap();
        assert!(Arc::ptr_eq(&advancement(&one, "shared"), &advancement(&other, "shared")));
        assert_eq!(advancement(&one, "shared stone").title, r#"{"text":"Stone Age"}"#);
        assert_eq!(advancement(&other, "shared stone").title, r#"{"text":"Steinzeit"}"#);
        let met = |session: &GeyserSession| session.advancements_cache().0.lock().progress.get("shared").unwrap().0.clone();
        assert!(Arc::ptr_eq(&met(&one), &met(&other)));

        // What one of them gets later is only for them
        send(&one, false, vec![], vec![progress("shared", &["a", "b"])]);
        assert_eq!((&met(&one).met[..], &met(&other).met[..]), (&["a".into(), "b".into()][..], &["a".into()][..]));
        // Nor does the other one lose theirs with it
        let weak = Arc::downgrade(&advancement(&one, "shared"));
        send(&one, true, vec![], vec![]);
        assert_eq!(weak.strong_count(), 1);
        send(&other, true, vec![], vec![]);
        assert_eq!(weak.strong_count(), 0, "nobody needs it anymore");
    }

    #[tokio::test]
    async fn new_advancements_show_a_toast() {
        let session = session().await;
        let advancements = || {
            vec![
                advancement("quiet", None, 0, 0),
                advancement("goal", None, 2, TOAST),
                advancement("challenge", None, 1, TOAST | HIDDEN),
                advancement("half", None, 0, TOAST),
            ]
        };
        let progress = || {
            vec![
                progress("quiet", &["a", "b"]),
                progress("goal", &["a", "b"]),
                progress("challenge", &["a", "b"]),
                progress("half", &["a"]),
            ]
        };
        // The player had them before
        send(&session, true, advancements(), progress());
        assert!(session.take_sent::<ToastRequestPacket>().is_empty());

        send(&session, false, advancements(), progress());
        let toasts = session.take_sent::<ToastRequestPacket>();
        let toasts: Vec<_> = toasts.iter().map(|toast| (toast.title.as_str(), toast.content.as_str())).collect();
        assert_eq!(
            toasts,
            [("§aadvancements.toast.goal", "§rgoal"), ("§dadvancements.toast.challenge", "§rchallenge")]
        );
    }
}
