//! The advancements of the player, and the forms that show them
//!
//! Ported from: org/geysermc/geyser/session/cache/AdvancementsCache.java
//! Ported from: org/geysermc/geyser/level/GeyserAdvancement.java

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use geyserite_protocol_java::packets::clientbound::{AdvancementData, CriterionProgress};
use geyserite_protocol_java::packets::ServerboundSeenAdvancementsPacket as Seen;
use parking_lot::Mutex;

use super::FormResponse;
use crate::session::{FormButton, GeyserSession};
use crate::text::{GeyserLocale, MinecraftLocale};
use crate::translator::text::convert_message;

const SHOWS_TOAST: i32 = 0x2;
const HIDDEN: i32 = 0x4;

const GREEN: &str = "§a";
const DARK_PURPLE: &str = "§5";
const LIGHT_PURPLE: &str = "§d";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdvancementType {
    Task,
    Challenge,
    Goal,
}

/// An advancement that can be shown to the player
#[derive(Debug)]
pub struct Advancement {
    id: String,
    /// `None` for the root of a category
    parent_id: Option<String>,
    /// A text component
    title: String,
    /// A text component
    description: String,
    advancement_type: AdvancementType,
    shows_toast: bool,
    is_hidden: bool,
    /// One of each list has to be fulfilled
    requirements: Vec<Vec<String>>,
}

impl Advancement {
    /// `None` if the server doesn't want it to be shown
    fn from_java(advancement: AdvancementData) -> Option<Self> {
        let display = advancement.display?;
        Some(Self {
            id: advancement.id,
            parent_id: advancement.parent,
            title: display.title,
            description: display.description,
            advancement_type: match display.frame_type {
                1 => AdvancementType::Challenge,
                2 => AdvancementType::Goal,
                _ => AdvancementType::Task,
            },
            shows_toast: display.flags & SHOWS_TOAST != 0,
            is_hidden: display.flags & HIDDEN != 0,
            requirements: advancement.requirements,
        })
    }

    fn color(&self) -> &'static str {
        if self.advancement_type == AdvancementType::Challenge { LIGHT_PURPLE } else { GREEN }
    }

    /// The title and the text of the message that tells the player about the advancement
    fn toast(&self, locale: &str) -> (String, String) {
        let title = match self.advancement_type {
            AdvancementType::Task => "advancements.toast.task",
            AdvancementType::Challenge => "advancements.toast.challenge",
            AdvancementType::Goal => "advancements.toast.goal",
        };
        let title = format!("{}{}", self.color(), MinecraftLocale::get_locale_string(title, locale));
        (title, convert_message(&self.title, locale))
    }
}

#[derive(Default)]
struct Advancements {
    /// Sorted, to always show them in the same order. In Java the order is arbitrary.
    advancements: BTreeMap<String, Arc<Advancement>>,
    /// The fulfilled criteria of each advancement
    progress: HashMap<String, Vec<String>>,
    /// The root of the open category
    category: Option<String>,
    is_form_open: bool,
}

impl Advancements {
    fn progress(&self, advancement: &Advancement) -> usize {
        let Some(fulfilled) = self.progress.get(&advancement.id) else { return 0 };
        advancement.requirements.iter().flatten().filter(|criterion| fulfilled.contains(criterion)).count()
    }

    fn is_earned(&self, advancement: &Advancement) -> bool {
        !advancement.requirements.is_empty() && self.progress(advancement) >= advancement.requirements.len()
    }

    fn is_visible(&self, advancement: &Advancement) -> bool {
        !advancement.is_hidden || self.is_earned(advancement)
    }

    fn parent(&self, advancement: &Advancement) -> Option<&Arc<Advancement>> {
        self.advancements.get(advancement.parent_id.as_ref()?)
    }

    /// The root of its category. An advancement without a known parent is the root itself.
    fn root_id<'a>(&'a self, advancement: &'a Advancement) -> &'a str {
        let mut root = advancement;
        // The parents of a broken data pack could form a circle
        for _ in 0..self.advancements.len() {
            match self.parent(root) {
                Some(parent) => root = parent,
                None => break,
            }
        }
        &root.id
    }
}

#[derive(Default)]
pub struct AdvancementsCache {
    state: Mutex<Advancements>,
}

impl AdvancementsCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Forgets all advancements, but not which category was open
    pub fn reset(&self) {
        let mut state = self.state.lock();
        state.advancements.clear();
        state.progress.clear();
    }

    pub fn remove(&self, id: &str) {
        self.state.lock().advancements.remove(id);
    }

    /// Unearned hidden advancements are stored as well, and not shown in the forms
    pub fn add(&self, advancement: AdvancementData) {
        let id = advancement.id.clone();
        let mut state = self.state.lock();
        match Advancement::from_java(advancement) {
            Some(advancement) => state.advancements.insert(id, Arc::new(advancement)),
            None => state.advancements.remove(&id),
        };
    }

    pub fn update_progress(&self, id: String, criteria: Vec<CriterionProgress>) {
        let fulfilled = criteria.into_iter().filter(|it| it.achieved.is_some()).map(|it| it.criterion);
        self.state.lock().progress.insert(id, fulfilled.collect());
    }

    /// The title and the text of the message about this advancement, if it was earned and has one
    pub fn toast(&self, id: &str, locale: &str) -> Option<(String, String)> {
        let state = self.state.lock();
        let advancement = state.advancements.get(id)?;
        (advancement.shows_toast && state.is_earned(advancement)).then(|| advancement.toast(locale))
    }

    /// The server opens another category
    pub fn select_category(&self, session: &GeyserSession, id: Option<String>) {
        let mut state = self.state.lock();
        if state.category == id {
            return;
        }
        state.category = id;
        let is_form_open = state.is_form_open;
        drop(state);

        if is_form_open {
            session.close_forms();
            self.show_form(session);
            self.state.lock().is_form_open = true;
        }
    }

    /// Shows the category that was open last, or all of them
    pub fn show_form(&self, session: &GeyserSession) {
        if self.state.lock().category.is_some() {
            self.show_list_form(session);
        } else {
            self.show_menu_form(session);
        }
    }

    /// Shows all categories
    fn show_menu_form(&self, session: &GeyserSession) {
        let locale = session.locale();
        let roots: Vec<_> = {
            let mut state = self.state.lock();
            state.is_form_open = true;
            let advancements = state.advancements.values();
            advancements.filter(|it| it.parent_id.is_none() && state.is_visible(it)).cloned().collect()
        };
        let buttons: Vec<_> =
            roots.iter().map(|root| FormButton::new(convert_message(&root.title, &locale))).collect();
        let content = if roots.is_empty() {
            MinecraftLocale::get_locale_string("advancements.empty", &locale)
        } else {
            String::new()
        };

        let handler = session.form_handler(move |session, response| {
            let cache = session.advancements_cache();
            match response {
                FormResponse::SimpleButton(button) => {
                    let Some(root) = usize::try_from(button).ok().and_then(|button| roots.get(button)) else {
                        return;
                    };
                    session.send_java_packet(&Seen::OpenedTab(root.id.clone()));
                    cache.state.lock().category = Some(root.id.clone());
                    cache.show_list_form(session);
                }
                _ => cache.state.lock().is_form_open = false,
            }
        });
        let title = MinecraftLocale::get_locale_string("gui.advancements", &locale);
        session.send_simple_form_with_handler(&title, &content, &buttons, Some(handler));
    }

    /// Shows all advancements of a category
    fn show_list_form(&self, session: &GeyserSession) {
        let locale = session.locale();
        let default_locale = GeyserLocale::get_default_locale();
        let state = self.state.lock();
        let Some(category) = state.category.as_ref().and_then(|id| state.advancements.get(id)).cloned() else {
            tracing::debug!("Not showing a category of advancements that doesn't exist");
            return;
        };
        let advancements: Vec<_> = state
            .advancements
            .values()
            .filter(|it| state.is_visible(it) && it.parent_id.is_some() && state.root_id(it) == category.id)
            .cloned()
            .collect();
        let mut buttons: Vec<_> = advancements
            .iter()
            .map(|advancement| {
                let color = if state.is_earned(advancement) { advancement.color() } else { "" };
                FormButton::new(format!("{color}{}\n", convert_message(&advancement.title, &default_locale)))
            })
            .collect();
        drop(state);
        buttons.push(back_button(&locale));

        let handler = session.form_handler(move |session, response| {
            let cache = session.advancements_cache();
            match response {
                FormResponse::SimpleButton(button) => {
                    match usize::try_from(button).ok().and_then(|button| advancements.get(button)) {
                        Some(advancement) => cache.show_info_form(session, advancement),
                        None => {
                            cache.show_menu_form(session);
                            cache.state.lock().category = None;
                            session.send_java_packet(&Seen::ClosedScreen);
                        }
                    }
                }
                // Java shows the same category again the next time, so it's not forgotten
                _ => cache.close(session),
            }
        });
        session.send_simple_form_with_handler(
            &convert_message(&category.title, &locale),
            &convert_message(&category.description, &locale),
            &buttons,
            Some(handler),
        );
    }

    /// Shows one advancement
    fn show_info_form(&self, session: &GeyserSession, advancement: &Arc<Advancement>) {
        let locale = session.locale();
        let content = self.describe(advancement, &locale);
        let handler = session.form_handler(|session, response| {
            let cache = session.advancements_cache();
            match response {
                FormResponse::SimpleButton(_) => cache.show_list_form(session),
                _ => cache.close(session),
            }
        });
        session.send_simple_form_with_handler(
            &convert_message(&advancement.title, &GeyserLocale::get_default_locale()),
            &content,
            &[back_button(&locale)],
            Some(handler),
        );
    }

    fn describe(&self, advancement: &Advancement, locale: &str) -> String {
        let state = self.state.lock();
        let geyser_text = |key, value: &str| GeyserLocale::get_player_locale_string(key, locale, &[value]);

        let color = if advancement.advancement_type == AdvancementType::Challenge { DARK_PURPLE } else { GREEN };
        let description = convert_message(&advancement.description, locale);
        let earned = if state.is_earned(advancement) { "gui.yes" } else { "gui.no" };
        let earned = MinecraftLocale::get_locale_string(earned, locale);
        let earned = geyser_text("geyser.advancements.earned", &earned);
        let mut content = format!("{color}{description}\n\n§f{earned}\n");

        if advancement.requirements.len() > 1 {
            let progress = MinecraftLocale::get_locale_string("advancements.progress", locale)
                .replacen("%s", &state.progress(advancement).to_string(), 1)
                .replacen("%s", &advancement.requirements.len().to_string(), 1);
            content += &geyser_text("geyser.advancements.progress", &progress);
            content.push('\n');
        }
        if state.category != advancement.parent_id {
            if let Some(parent) = state.parent(advancement) {
                content += &geyser_text("geyser.advancements.parentid", &convert_message(&parent.title, locale));
            }
        }
        content
    }

    fn close(&self, session: &GeyserSession) {
        self.state.lock().is_form_open = false;
        session.send_java_packet(&Seen::ClosedScreen);
    }
}

fn back_button(locale: &str) -> FormButton {
    // Geyser has no text for it, but Bedrock does
    FormButton::new(GeyserLocale::get_player_locale_string("gui.back", locale, &[]))
}

#[cfg(test)]
#[path = "advancements_tests.rs"]
mod tests;
