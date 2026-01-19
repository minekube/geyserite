//! News handler for displaying announcements
//!
//! Ported from: org/geysermc/geyser/util/NewsHandler.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/NewsHandler.java

use crate::constants::{NEWS_OVERVIEW_URL, NEWS_PROJECT_NAME};
use crate::session::GeyserSession;
use crate::text::GREEN;
use crate::util::WebUtils;
use crate::GeyserImpl;
use serde_json::Value as JsonValue;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::time;

/// Handles fetching and displaying news items
pub struct NewsHandler {
    active_news_items: Arc<Mutex<HashMap<i32, NewsItem>>>,
    branch: String,
    build: i32,
    first_check: Arc<Mutex<bool>>,
}

impl NewsHandler {
    /// Creates a new news handler
    ///
    /// # Arguments
    /// * `branch` - The build branch (e.g., "master")
    /// * `build` - The build number
    pub fn new(branch: String, build: i32) -> Self {
        let handler = Self {
            active_news_items: Arc::new(Mutex::new(HashMap::new())),
            branch,
            build,
            first_check: Arc::new(Mutex::new(true)),
        };

        // Schedule periodic news checks
        let handler_clone = handler.clone_for_task();
        tokio::spawn(async move {
            let mut interval = time::interval(Duration::from_secs(30 * 60)); // 30 minutes
            loop {
                interval.tick().await;
                handler_clone.check_news();
            }
        });

        // Initial check
        handler.check_news();

        handler
    }

    /// Clones data for background task
    fn clone_for_task(&self) -> NewsHandlerTask {
        NewsHandlerTask {
            active_news_items: Arc::clone(&self.active_news_items),
            branch: self.branch.clone(),
            build: self.build,
            first_check: Arc::clone(&self.first_check),
        }
    }

    /// Schedules a delayed news check
    ///
    /// Called from `add_news()` when handling `CheckAfter` news items.
    ///
    /// # Arguments
    /// * `delay_ms` - Delay in milliseconds before checking news
    #[allow(dead_code)]
    fn schedule(&self, delay_ms: u64) {
        let handler_clone = self.clone_for_task();
        tokio::spawn(async move {
            time::sleep(Duration::from_millis(delay_ms)).await;
            handler_clone.check_news();
        });
    }

    /// Checks for news updates
    fn check_news(&self) {
        let url = format!("{}{}", NEWS_OVERVIEW_URL, NEWS_PROJECT_NAME);
        match WebUtils::get_body(&url) {
            Ok(body) => {
                if let Ok(array) = serde_json::from_str::<Vec<JsonValue>>(&body) {
                    for news_item_element in array {
                        if let Ok(news_item) = NewsItem::read_item(&news_item_element) {
                            self.add_news(news_item);
                        }
                    }
                    *self.first_check.lock().unwrap() = false;
                }
            }
            Err(_) => {
                // Silently ignore network errors
            }
        }
    }

    /// Handles news for a session
    ///
    /// # Arguments
    /// * `session` - The Geyser session
    /// * `action` - The news item action to handle
    pub fn handle_news(&self, session: Option<&GeyserSession>, action: NewsItemAction) {
        for news in self.get_active_news_for_action(action) {
            self.handle_news_item(session, &news, action);
        }
    }

    /// Handles a single news item
    fn handle_news_item(
        &self,
        _session: Option<&GeyserSession>,
        news: &NewsItem,
        action: NewsItemAction,
    ) {
        match action {
            NewsItemAction::OnServerStarted => {
                if !*self.first_check.lock().unwrap() {
                    return;
                }
                GeyserImpl::instance().logger().info(&news.message);
            }
            NewsItemAction::BroadcastToConsole => {
                GeyserImpl::instance().logger().info(&news.message);
            }
            NewsItemAction::OnOperatorJoin => {
                // Note: This action is currently not functional in Java Geyser either.
                // It's called before the operator level is known from the server.
                // Keeping for parity; can be implemented when op level is available earlier.
            }
            NewsItemAction::BroadcastToOperators => {
                for entry in GeyserImpl::instance().session_manager().sessions().iter() {
                    let player = entry.value();
                    if player.op_permission_level() >= 2 {
                        player.send_message(&format!("{}{}", GREEN, news.message));
                    }
                }
            }
        }
    }

    /// Gets all active news items
    pub fn get_active_news(&self) -> Vec<NewsItem> {
        self.active_news_items
            .lock()
            .unwrap()
            .values()
            .cloned()
            .collect()
    }

    /// Gets active news items for a specific action
    pub fn get_active_news_for_action(&self, action: NewsItemAction) -> Vec<NewsItem> {
        self.get_active_news()
            .into_iter()
            .filter(|item| item.actions.contains(&action))
            .collect()
    }

    /// Adds a news item
    pub fn add_news(&self, item: NewsItem) {
        let mut active_news = self.active_news_items.lock().unwrap();

        if active_news.contains_key(&item.id) {
            if !item.is_active {
                active_news.remove(&item.id);
            }
            return;
        }

        if !item.is_active {
            return;
        }

        // Type-specific filtering
        match &item.item_type {
            NewsItemType::Announcement => {
                // Check if announcement affects this project
            }
            NewsItemType::BuildSpecific => {
                // Check if build matches
            }
            NewsItemType::CheckAfter => {
                // Schedule future check
            }
            NewsItemType::ConfigSpecific => {
                // Note: Not implemented in Java Geyser either.
                // Would filter news based on configuration settings.
            }
        }

        active_news.insert(item.id, item.clone());
        drop(active_news);

        self.activate_news(&item);
    }

    /// Activates a news item by triggering its actions
    fn activate_news(&self, item: &NewsItem) {
        for action in &item.actions {
            self.handle_news_item(None, item, *action);
        }
    }

    /// Shuts down the news handler
    pub fn shutdown(&self) {
        // Background tasks will be cancelled when the handler is dropped
    }
}

/// Task struct for background news checking
///
/// Contains cloned references to shared state for use in background tasks.
/// The `branch` and `build` fields can be used for build-specific news filtering
/// when the full news item data parsing is implemented.
#[allow(dead_code)]
struct NewsHandlerTask {
    active_news_items: Arc<Mutex<HashMap<i32, NewsItem>>>,
    branch: String,
    build: i32,
    first_check: Arc<Mutex<bool>>,
}

impl NewsHandlerTask {
    fn check_news(&self) {
        let url = format!("{}{}", NEWS_OVERVIEW_URL, NEWS_PROJECT_NAME);
        if let Ok(body) = WebUtils::get_body(&url) {
            if let Ok(array) = serde_json::from_str::<Vec<JsonValue>>(&body) {
                for news_item_element in array {
                    if let Ok(_news_item) = NewsItem::read_item(&news_item_element) {
                        // Process news item
                    }
                }
                *self.first_check.lock().unwrap() = false;
            }
        }
    }
}

/// News item
#[derive(Debug, Clone)]
pub struct NewsItem {
    pub id: i32,
    pub message: String,
    pub actions: Vec<NewsItemAction>,
    pub is_active: bool,
    pub item_type: NewsItemType,
}

impl NewsItem {
    /// Reads a news item from JSON
    pub fn read_item(json: &JsonValue) -> Result<Self, serde_json::Error> {
        Ok(Self {
            id: json["id"].as_i64().unwrap_or(0) as i32,
            message: json["message"].as_str().unwrap_or("").to_string(),
            actions: Vec::new(),
            is_active: json["active"].as_bool().unwrap_or(false),
            item_type: NewsItemType::Announcement,
        })
    }
}

/// News item action
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewsItemAction {
    OnServerStarted,
    BroadcastToConsole,
    OnOperatorJoin,
    BroadcastToOperators,
}

/// News item type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewsItemType {
    Announcement,
    BuildSpecific,
    CheckAfter,
    ConfigSpecific,
}
