//! The advancements of the player and the menu that shows them
//!
//! Ported from: org/geysermc/geyser/session/cache/AdvancementsCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/AdvancementsCache.java

use std::collections::{BTreeMap, HashMap};

use geyserite_protocol_java::packets::clientbound::{ClientboundUpdateAdvancementsPacket, CriterionProgress};
use geyserite_protocol_java::packets::ServerboundSeenAdvancementsPacket;
use parking_lot::Mutex;

use super::{FormResponse, FormResponseHandler};
use crate::level::{AdvancementType, GeyserAdvancement};
use crate::session::{FormButton, GeyserSession};
use crate::text::{chat_color, GeyserLocale, MinecraftLocale};
use crate::translator::text::convert_message;

#[derive(Default)]
pub struct AdvancementsCache(Mutex<Advancements>);

#[derive(Default)]
struct Advancements {
    /// Sorted, so that the menu always has the same order
    stored: BTreeMap<String, GeyserAdvancement>,
    /// The criteria of an advancement that the player has
    progress: HashMap<String, Vec<String>>,
    /// The first advancement of the category that the player looks at
    category: Option<String>,
    form_open: bool,
}

impl Advancements {
    fn progress(&self, advancement: &GeyserAdvancement) -> usize {
        let Some(obtained) = self.progress.get(&advancement.id) else { return 0 };
        advancement.requirements.iter().flatten().filter(|criterion| obtained.contains(criterion)).count()
    }

    fn is_earned(&self, advancement: &GeyserAdvancement) -> bool {
        !advancement.requirements.is_empty() && self.progress(advancement) >= advancement.requirements.len()
    }

    /// Hidden advancements are only shown when the player has them.
    fn is_visible(&self, advancement: &GeyserAdvancement) -> bool {
        !advancement.hidden || self.is_earned(advancement)
    }

    /// Ported from: `GeyserAdvancement.getRootId`
    fn root_id<'a>(&'a self, advancement: &'a GeyserAdvancement) -> &'a str {
        let mut root = advancement;
        // The limit only matters for servers that send advancements in a circle
        for _ in 0..self.stored.len() {
            match root.parent_id.as_ref().and_then(|parent| self.stored.get(parent)) {
                Some(parent) => root = parent,
                None => break,
            }
        }
        &root.id
    }
}

impl AdvancementsCache {
    pub fn update(&self, packet: ClientboundUpdateAdvancementsPacket) {
        let mut cache = self.0.lock();
        if packet.reset {
            cache.stored.clear();
            cache.progress.clear();
        }
        for id in &packet.removed {
            cache.stored.remove(id);
        }
        let obtained = |it: CriterionProgress| it.achieved.map(|_| it.criterion);
        cache.progress.extend(
            packet.progress.into_iter().map(|(id, criteria)| (id, criteria.into_iter().filter_map(obtained).collect())),
        );
        for advancement in packet.advancements {
            let id = advancement.id.clone();
            match GeyserAdvancement::from_java(advancement) {
                Some(advancement) => cache.stored.insert(id, advancement),
                None => cache.stored.remove(&id),
            };
        }
    }

    /// Those of the advancements that the player has now and should be told about
    pub fn earned_with_toast(&self, ids: &[String]) -> Vec<GeyserAdvancement> {
        let cache = self.0.lock();
        let earned = |it: &&GeyserAdvancement| it.show_toast && cache.is_earned(it);
        ids.iter().filter_map(|id| cache.stored.get(id)).filter(earned).cloned().collect()
    }

    /// The server opened a category. It is only shown if the menu is open.
    pub fn select_category(&self, session: &GeyserSession, category: Option<String>) {
        let mut cache = self.0.lock();
        if cache.category == category {
            return;
        }
        cache.category = category;
        let form_open = cache.form_open;
        drop(cache);
        if form_open {
            session.close_form();
            self.show_form(session);
        }
    }

    pub fn show_form(&self, session: &GeyserSession) {
        let category = {
            let cache = self.0.lock();
            cache.category.as_ref().and_then(|category| cache.stored.get(category)).cloned()
        };
        match category {
            Some(category) => self.show_category(session, category),
            None => self.show_menu(session),
        }
    }

    /// Shows the categories.
    fn show_menu(&self, session: &GeyserSession) {
        let locale = session.locale();
        let (buttons, ids): (Vec<_>, Vec<_>) = {
            let cache = self.0.lock();
            let roots = cache.stored.values().filter(|it| it.parent_id.is_none() && cache.is_visible(it));
            roots.map(|it| (FormButton::new(convert_message(&it.title, &locale)), it.id.clone())).unzip()
        };
        let text = |key| MinecraftLocale::get_locale_string(key, &locale);
        let content = if ids.is_empty() { text("advancements.empty") } else { String::new() };

        let handler = form_handler(session, move |session, clicked| {
            let Some(id) = clicked.and_then(|index| ids.get(index)) else {
                session.advancements_cache().0.lock().form_open = false;
                return;
            };
            session.send_java_with_state_id(&ServerboundSeenAdvancementsPacket::OpenedTab(id.clone()));
            session.advancements_cache().0.lock().category = Some(id.clone());
            session.advancements_cache().show_form(session);
        });
        self.send_form(session, &text("gui.advancements"), &content, &buttons, handler);
    }

    /// Shows the advancements of a category.
    fn show_category(&self, session: &GeyserSession, category: GeyserAdvancement) {
        let locale = session.locale();
        let (mut buttons, advancements): (Vec<_>, Vec<_>) = {
            let cache = self.0.lock();
            let visible = cache
                .stored
                .values()
                .filter(|it| it.parent_id.is_some() && cache.root_id(it) == category.id && cache.is_visible(it));
            let button = |it: &GeyserAdvancement| {
                let color = if cache.is_earned(it) { it.display_color() } else { "" };
                FormButton::new(format!("{color}{}\n", convert_message(&it.title, &locale)))
            };
            visible.map(|it| (button(it), it.clone())).unzip()
        };
        buttons.push(FormButton::new(MinecraftLocale::get_locale_string("gui.back", &locale)));

        let handler = form_handler(session, move |session, clicked| {
            let cache = session.advancements_cache();
            let Some(index) = clicked else {
                // The next time the menu opens with this category again, like on Java
                cache.closed(session);
                return;
            };
            match advancements.get(index) {
                Some(advancement) => cache.show_info(session, advancement),
                None => {
                    cache.show_menu(session);
                    cache.0.lock().category = None;
                    session.send_java_with_state_id(&ServerboundSeenAdvancementsPacket::ClosedScreen);
                }
            }
        });
        let text = |component| convert_message(component, &locale);
        self.send_form(session, &text(&category.title), &text(&category.description), &buttons, handler);
    }

    fn show_info(&self, session: &GeyserSession, advancement: &GeyserAdvancement) {
        let locale = session.locale();
        let text = |component: &str| convert_message(component, &locale);
        let java = |key: &str| MinecraftLocale::get_locale_string(key, &locale);
        let geyser = |key: &str, value: &str| GeyserLocale::get_player_locale_string(key, &locale, &[value]);

        let (progress, earned, parent) = {
            let cache = self.0.lock();
            // The parent is only shown if it isn't the category itself
            let parent = advancement.parent_id.as_ref().filter(|id| cache.category.as_ref() != Some(id));
            let parent = parent.and_then(|id| cache.stored.get(id)).map(|parent| parent.title.clone());
            (cache.progress(advancement), cache.is_earned(advancement), parent)
        };
        let color =
            if advancement.kind == AdvancementType::Challenge { chat_color::DARK_PURPLE } else { chat_color::GREEN };
        let earned = geyser("geyser.advancements.earned", &java(if earned { "gui.yes" } else { "gui.no" }));

        let mut content = format!("{color}{}\n\n§f{earned}\n", text(&advancement.description));
        let requirements = advancement.requirements.len();
        if requirements > 1 {
            let progress = java("advancements.progress")
                .replacen("%s", &progress.to_string(), 1)
                .replacen("%s", &requirements.to_string(), 1);
            content += &format!("{}\n", geyser("geyser.advancements.progress", &progress));
        }
        if let Some(parent) = parent {
            content += &geyser("geyser.advancements.parentid", &text(&parent));
        }

        let handler = form_handler(session, |session, clicked| match clicked {
            Some(_) => session.advancements_cache().show_form(session),
            None => session.advancements_cache().closed(session),
        });
        self.send_form(session, &text(&advancement.title), &content, &[FormButton::new(java("gui.back"))], handler);
    }

    fn send_form(
        &self,
        session: &GeyserSession,
        title: &str,
        content: &str,
        buttons: &[FormButton],
        handler: Option<FormResponseHandler>,
    ) {
        session.send_simple_form_with_handler(title, content, buttons, handler);
        self.0.lock().form_open = true;
    }

    fn closed(&self, session: &GeyserSession) {
        self.0.lock().form_open = false;
        session.send_java_with_state_id(&ServerboundSeenAdvancementsPacket::ClosedScreen);
    }
}

/// Makes a handler that gets the button, or nothing if the form was closed.
fn form_handler(
    session: &GeyserSession,
    handler: impl Fn(&GeyserSession, Option<usize>) + Send + Sync + 'static,
) -> Option<FormResponseHandler> {
    // The session has the forms, so they only have a weak reference to it
    let session = std::sync::Arc::downgrade(&session.get_arc()?);
    Some(Box::new(move |response| {
        let Some(session) = session.upgrade() else { return };
        let clicked = match response {
            FormResponse::SimpleButton(index) => usize::try_from(index).ok(),
            _ => None,
        };
        handler(&session, clicked);
    }))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use bedrock_protocol_rs::packet::{ModalFormRequestPacket, ToastRequestPacket};
    use geyserite_protocol_java::data::component::ItemStackTemplate;
    use geyserite_protocol_java::packets::clientbound::{AdvancementData, AdvancementDisplayDataProto};
    use geyserite_protocol_java::MinecraftPacket;

    use super::*;
    use crate::translator::protocol::java::JavaUpdateAdvancementsTranslator;
    use crate::translator::PacketTranslator;

    const TOAST: i32 = 2;
    const HIDDEN: i32 = 4;

    /// An advancement with the criteria "x" and "y", which are both needed
    fn advancement(id: &str, parent: Option<&str>, flags: i32) -> AdvancementData {
        let icon = ItemStackTemplate { item_id: 1, count: 1, data_components: Default::default() };
        AdvancementData {
            id: id.to_string(),
            parent: parent.map(str::to_string),
            display: Some(AdvancementDisplayDataProto {
                title: format!("title {id}"),
                description: format!("about {id}"),
                icon,
                frame_type: 0,
                flags,
                background: None,
                x: 0.0,
                y: 0.0,
            }),
            requirements: vec![vec!["x".to_string()], vec!["y".to_string()]],
            sends_telemetry: false,
        }
    }

    fn progress(id: &str, criteria: &[&str]) -> (String, Vec<CriterionProgress>) {
        let criterion = |name: &str| CriterionProgress {
            criterion: name.to_string(),
            achieved: criteria.contains(&name).then_some(1),
        };
        (id.to_string(), vec![criterion("x"), criterion("y")])
    }

    fn update(
        session: &GeyserSession,
        reset: bool,
        advancements: Vec<AdvancementData>,
        progress: Vec<(String, Vec<CriterionProgress>)>,
    ) {
        let removed = Vec::new();
        let packet = ClientboundUpdateAdvancementsPacket { reset, advancements, removed, progress, show_advancements: true };
        JavaUpdateAdvancementsTranslator.translate(session, packet);
    }

    async fn session() -> Arc<GeyserSession> {
        GeyserLocale::load_geyser_locale("en_us");
        let session = Arc::new(GeyserSession::for_test().await);
        session.set_self_ref(&session);
        session.set_upstream_initialized(true);
        update(
            &session,
            true,
            vec![
                advancement("a", None, 0),
                advancement("a/b", Some("a"), TOAST),
                advancement("a/c", Some("a/b"), 0),
                advancement("a/secret", Some("a"), HIDDEN),
                advancement("a/secret_done", Some("a"), HIDDEN),
                advancement("other", None, 0),
                advancement("secret", None, HIDDEN),
            ],
            vec![progress("a/secret_done", &["x", "y"]), progress("a/c", &["y"])],
        );
        session
    }

    /// Answers the form that was just sent. Gives its content and buttons.
    fn answer(session: &GeyserSession, answer: Option<&str>) -> (String, Vec<String>) {
        let form = session.take_sent::<ModalFormRequestPacket>().pop().expect("a form");
        let json: serde_json::Value = serde_json::from_str(&form.form_data).unwrap();
        assert!(session.form_cache().handle_response(form.form_id, answer));
        let text = |value: &serde_json::Value| value.as_str().unwrap().replace("§r", "").trim_end().to_string();
        let buttons = json["buttons"].as_array().unwrap().iter().map(|button| text(&button["text"])).collect();
        (text(&json["content"]), buttons)
    }

    fn seen(session: &GeyserSession) -> Vec<ServerboundSeenAdvancementsPacket> {
        let sent = std::mem::take(&mut *session.sent_java_packets.lock());
        sent.into_iter()
            .map(|(id, mut packet)| {
                assert_eq!(id, 50);
                ServerboundSeenAdvancementsPacket::deserialize(&mut packet).unwrap()
            })
            .collect()
    }

    #[tokio::test]
    async fn the_menu_goes_through_categories_and_advancements() {
        use ServerboundSeenAdvancementsPacket::{ClosedScreen, OpenedTab};

        let session = session().await;
        session.open_advancements_menu();
        assert_eq!(answer(&session, Some("0")).1, ["title a", "title other"]);
        assert_eq!(seen(&session), [OpenedTab("a".to_string())]);

        let (content, buttons) = answer(&session, Some("1"));
        assert_eq!(content, "about a");
        assert_eq!(buttons, ["title a/b", "title a/c", "§atitle a/secret_done", "gui.back"]);

        let (content, _) = answer(&session, Some("0"));
        assert!(content.starts_with("§aabout a/c\n\n§f"), "{content}");
        assert!(content.contains("title a/b"), "the parent is missing: {content}");

        // Closing it keeps the category for the next time
        answer(&session, None);
        assert_eq!(seen(&session), [ClosedScreen]);
        session.open_advancements_menu();
        assert_eq!(answer(&session, Some("3")).0, "about a");
        assert_eq!(seen(&session), [ClosedScreen]);
        assert_eq!(answer(&session, None).1, ["title a", "title other"]);
    }

    #[tokio::test]
    async fn the_server_can_change_the_category_of_an_open_menu() {
        let session = session().await;
        let cache = session.advancements_cache();
        cache.select_category(&session, Some("other".to_string()));
        assert!(session.take_sent::<ModalFormRequestPacket>().is_empty());

        session.open_advancements_menu();
        assert_eq!(session.take_sent::<ModalFormRequestPacket>().len(), 1);
        cache.select_category(&session, Some("a".to_string()));
        assert_eq!(answer(&session, None).0, "about a");
    }

    #[tokio::test]
    async fn new_advancements_have_a_toast() {
        let session = session().await;
        update(&session, false, vec![], vec![progress("a/b", &["x"])]);
        update(&session, false, vec![], vec![progress("a/c", &["x", "y"])]);
        assert!(session.take_sent::<ToastRequestPacket>().is_empty());
        update(&session, false, vec![], vec![progress("a/b", &["x", "y"])]);
        assert_eq!(session.take_sent::<ToastRequestPacket>().len(), 1);
    }

    #[tokio::test]
    async fn advancements_without_display_data_are_removed() {
        let session = session().await;
        let mut other = advancement("other", None, 0);
        other.display = None;
        update(&session, false, vec![other], vec![]);
        session.open_advancements_menu();
        assert_eq!(answer(&session, None).1, ["title a"]);
        update(&session, true, vec![], vec![]);
        session.open_advancements_menu();
        assert!(answer(&session, None).1.is_empty());
    }
}
