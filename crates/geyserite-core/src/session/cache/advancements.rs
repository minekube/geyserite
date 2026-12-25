//! The advancements of the player and the forms that show them
//!
//! Ported from: org/geysermc/geyser/session/cache/AdvancementsCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/AdvancementsCache.java

use std::collections::{BTreeMap, HashMap};

use geyserite_protocol_java::packets::ServerboundSeenAdvancementsPacket;
use parking_lot::{Mutex, MutexGuard};

use crate::level::geyser_advancement::{AdvancementType, GeyserAdvancement};
use crate::session::form::Form;
use crate::session::GeyserSession;
use crate::text::{chat_color, GeyserLocale, MinecraftLocale};
use crate::translator::text::convert_message;

/// What the server sent about the advancements
#[derive(Default)]
pub struct Advancements {
    /// When the player fulfilled which criteria of an advancement
    pub progress: HashMap<String, HashMap<String, i64>>,
    pub advancements: BTreeMap<String, GeyserAdvancement>,
}

impl Advancements {
    pub fn is_earned(&self, advancement: &GeyserAdvancement) -> bool {
        !advancement.requirements.is_empty() && self.progress(advancement) >= advancement.requirements.len()
    }

    fn progress(&self, advancement: &GeyserAdvancement) -> usize {
        let Some(progress) = self.progress.get(&advancement.id) else {
            return 0;
        };
        advancement.requirements.iter().flatten().filter(|criterion| progress.contains_key(*criterion)).count()
    }

    /// Hidden advancements are a secret until the player has them
    fn is_visible(&self, advancement: &GeyserAdvancement) -> bool {
        self.is_earned(advancement) || !advancement.hidden
    }
}

#[derive(Default)]
struct Shown {
    category: Option<String>,
    form_open: bool,
}

#[derive(Default)]
pub struct AdvancementsCache {
    stored: Mutex<Advancements>,
    shown: Mutex<Shown>,
}

impl AdvancementsCache {
    pub fn stored(&self) -> MutexGuard<'_, Advancements> {
        self.stored.lock()
    }

    /// Opens another category, also in the form that the player looks at
    pub fn set_current_category(&self, session: &GeyserSession, category: Option<String>) {
        let form_open = {
            let mut shown = self.shown.lock();
            if shown.category == category {
                return;
            }
            shown.category = category;
            shown.form_open
        };
        if form_open {
            session.close_form();
            self.show_form(session);
            self.shown.lock().form_open = true;
        }
    }

    /// Shows the category that was open the last time, or all of them
    pub fn show_form(&self, session: &GeyserSession) {
        if self.shown.lock().category.is_none() {
            self.show_menu_form(session);
        } else {
            self.show_list_form(session);
        }
    }

    fn show_menu_form(&self, session: &GeyserSession) {
        let locale = session.locale();
        let mut form = Form::simple("gui.advancements").translated(MinecraftLocale::get_locale_string, &locale);
        let mut roots = Vec::new();
        {
            let stored = self.stored();
            for advancement in stored.advancements.values() {
                if advancement.parent_id.is_none() && stored.is_visible(advancement) {
                    form = form.button(&convert_message(&advancement.title, &locale));
                    roots.push(advancement.id.clone());
                }
            }
        }
        if roots.is_empty() {
            form = form.content("advancements.empty");
        }
        self.shown.lock().form_open = true;
        session.send_form(form.on_button(move |session, button| {
            let cache = session.advancements_cache();
            let Some(button) = button else {
                cache.shown.lock().form_open = false;
                return;
            };
            let category = roots.swap_remove(button);
            session.send_java_packet(&ServerboundSeenAdvancementsPacket::OpenedTab(category.clone()));
            cache.shown.lock().category = Some(category);
            cache.show_list_form(session);
        }));
    }

    fn show_list_form(&self, session: &GeyserSession) {
        let locale = session.locale();
        let Some(category) = self.shown.lock().category.clone() else {
            return;
        };
        let mut visible = Vec::new();
        let mut form;
        {
            let stored = self.stored();
            let Some(root) = stored.advancements.get(&category) else {
                tracing::debug!("The server opened a category of advancements that it didn't send");
                return;
            };
            form = Form::simple(&convert_message(&root.title, &locale))
                .content(&convert_message(&root.description, &locale));
            for advancement in stored.advancements.values() {
                if advancement.parent_id.is_some()
                    && stored.is_visible(advancement)
                    && advancement.root_id(&stored.advancements) == category
                {
                    let color = if stored.is_earned(advancement) { advancement.display_color() } else { "" };
                    let title = convert_message(&advancement.title, &GeyserLocale::get_default_locale());
                    form = form.button(&format!("{color}{title}\n"));
                    visible.push(advancement.clone());
                }
            }
        }
        form = form.button(&GeyserLocale::get_player_locale_string("gui.back", &locale, &[]));
        session.send_form(form.on_button(move |session, button| {
            let cache = session.advancements_cache();
            match button {
                // The category stays, so that it is shown again the next time
                None => cache.closed(session),
                Some(button) if button < visible.len() => cache.show_info_form(session, &visible[button]),
                Some(_) => {
                    cache.show_menu_form(session);
                    cache.shown.lock().category = None;
                    session.send_java_packet(&ServerboundSeenAdvancementsPacket::ClosedScreen);
                }
            }
        }));
    }

    fn show_info_form(&self, session: &GeyserSession, advancement: &GeyserAdvancement) {
        let locale = session.locale();
        let geyser = |key: &str, value: &str| GeyserLocale::get_player_locale_string(key, &locale, &[value]);
        let color = match advancement.advancement_type {
            AdvancementType::Challenge => chat_color::DARK_PURPLE,
            AdvancementType::Task | AdvancementType::Goal => chat_color::GREEN,
        };
        let stored = self.stored();
        let earned = if stored.is_earned(advancement) { "gui.yes" } else { "gui.no" };
        let earned = MinecraftLocale::get_locale_string(earned, &locale);
        let mut content = format!(
            "{color}{}\n\n§f{}\n",
            convert_message(&advancement.description, &locale),
            geyser("geyser.advancements.earned", &earned)
        );
        let requirements = advancement.requirements.len();
        if requirements > 1 {
            let progress = MinecraftLocale::get_locale_string("advancements.progress", &locale)
                .replacen("%s", &stored.progress(advancement).to_string(), 1)
                .replacen("%s", &requirements.to_string(), 1);
            content += &geyser("geyser.advancements.progress", &progress);
            content.push('\n');
        }
        let parent = advancement.parent_id.as_ref().filter(|id| self.shown.lock().category.as_ref() != Some(id));
        if let Some(parent) = parent.and_then(|id| stored.advancements.get(id)) {
            content += &geyser("geyser.advancements.parentid", &convert_message(&parent.title, &locale));
        }
        drop(stored);

        let form = Form::simple(&convert_message(&advancement.title, &GeyserLocale::get_default_locale()))
            .content(&content)
            .button(&GeyserLocale::get_player_locale_string("gui.back", &locale, &[]));
        session.send_form(form.on_button(|session, button| {
            let cache = session.advancements_cache();
            match button {
                Some(_) => cache.show_list_form(session),
                None => cache.closed(session),
            }
        }));
    }

    fn closed(&self, session: &GeyserSession) {
        self.shown.lock().form_open = false;
        session.send_java_packet(&ServerboundSeenAdvancementsPacket::ClosedScreen);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use bedrock_protocol_rs::packet::{ModalFormRequestPacket, ModalFormResponsePacket};
    use serde_json::{json, Value};

    use super::*;

    fn advancement(id: &str, parent: Option<&str>, hidden: bool) -> GeyserAdvancement {
        GeyserAdvancement {
            id: id.to_string(),
            parent_id: parent.map(str::to_string),
            requirements: vec![vec!["a".to_string()], vec!["b".to_string()]],
            title: format!(r#"{{"text":"title of {id}"}}"#),
            description: format!(r#"{{"text":"about {id}"}}"#),
            advancement_type: AdvancementType::Challenge,
            show_toast: false,
            hidden,
        }
    }

    async fn player() -> Arc<GeyserSession> {
        let session = GeyserSession::shared_for_test().await;
        session.set_upstream_initialized(true);
        let mut stored = session.advancements_cache().stored();
        for advancement in [
            advancement("husbandry", None, false),
            advancement("story", None, false),
            advancement("secret", None, true),
            advancement("story/iron", Some("story"), false),
            advancement("story/diamond", Some("story/iron"), false),
            advancement("story/hidden", Some("story"), true),
            advancement("story/found", Some("story"), true),
            advancement("lost", Some("unknown"), false),
        ] {
            stored.advancements.insert(advancement.id.clone(), advancement);
        }
        let progress = |criteria: &[&str]| criteria.iter().map(|criterion| (criterion.to_string(), 5)).collect();
        stored.progress.insert("story/found".to_string(), progress(&["a", "b"]));
        stored.progress.insert("story/diamond".to_string(), progress(&["b"]));
        drop(stored);
        session
    }

    struct Player(Arc<GeyserSession>, u32);

    impl Player {
        fn form(&mut self) -> Value {
            let packet = self.0.take_sent::<ModalFormRequestPacket>().pop().expect("a form");
            self.1 = packet.form_id;
            serde_json::from_str(&packet.form_data).unwrap()
        }

        fn buttons(&mut self) -> Vec<String> {
            let form = self.form();
            form["buttons"].as_array().unwrap().iter().map(|button| button["text"].to_string()).collect()
        }

        fn click(&self, button: Option<usize>) {
            let form_data = button.map(|button| button.to_string());
            let packet = ModalFormResponsePacket { form_id: self.1, form_data, cancel_reason: None };
            self.0.form_cache().handle_response(&self.0, &packet);
        }

        /// How often the server heard that a category was opened and closed
        fn seen(&self) -> usize {
            std::mem::take(&mut *self.0.sent_java_packets.lock()).len()
        }
    }

    #[tokio::test]
    async fn the_player_goes_through_the_categories_and_back() {
        let session = player().await;
        let mut player = Player(session.clone(), 0);
        session.advancements_cache().show_form(&session);
        let categories = player.buttons();
        assert_eq!(categories.len(), 2);
        assert!(categories[0].contains("title of husbandry"));

        player.click(Some(1));
        assert_eq!(player.seen(), 1);
        let buttons = player.buttons();
        assert_eq!(buttons.len(), 4);
        assert!(buttons[0].contains("title of story/diamond"));
        assert!(buttons[1].starts_with("\"§d") && buttons[1].contains("title of story/found"));
        assert!(buttons[2].contains("title of story/iron"));

        player.click(Some(0));
        let info = player.form();
        let content = info["content"].as_str().unwrap();
        assert!(content.starts_with("§5") && content.contains("about story/diamond"), "{content}");
        assert_eq!(info["buttons"], json!([{ "text": "gui.back" }]));

        player.click(Some(0));
        assert_eq!(player.buttons().len(), 4);
        player.click(Some(3));
        assert_eq!(player.seen(), 1);
        assert_eq!(player.buttons().len(), 2);
        player.click(None);
        assert_eq!(player.seen(), 0);
        assert!(!session.advancements_cache().shown.lock().form_open);
    }

    #[tokio::test]
    async fn the_server_can_only_change_the_category_of_an_open_form() {
        let session = player().await;
        let mut player = Player(session.clone(), 0);
        let cache = session.advancements_cache();
        cache.set_current_category(&session, Some("story".to_string()));
        assert!(session.take_sent::<ModalFormRequestPacket>().is_empty());

        cache.show_form(&session);
        assert_eq!(player.buttons().len(), 4);
        // Java doesn't count this form as open, only the menu and what is opened from there
        cache.set_current_category(&session, None);
        assert!(session.take_sent::<ModalFormRequestPacket>().is_empty());
        player.click(None);
        cache.show_form(&session);
        assert_eq!(player.buttons().len(), 2);
        cache.set_current_category(&session, Some("husbandry".to_string()));
        assert_eq!(player.buttons().len(), 1);
    }

    #[test]
    fn a_loop_of_parents_ends() {
        let advancements: BTreeMap<_, _> = [("a", "b"), ("b", "a")]
            .map(|(id, parent)| (id.to_string(), advancement(id, Some(parent), false)))
            .into_iter()
            .collect();
        assert_eq!(advancements["a"].root_id(&advancements), "a");
    }
}
