//! Shows news of the GeyserMC team in the console and to operators.
//!
//! Ported from: org/geysermc/geyser/util/NewsHandler.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/NewsHandler.java

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use parking_lot::Mutex;
use tokio::task::JoinHandle;
use tracing::{debug, info};

use super::news_item::{NewsData, NewsItem, NewsItemAction};
use super::WebUtils;
use crate::constants::{NEWS_OVERVIEW_URL, NEWS_PROJECT_NAME};
use crate::geyser::Geyser;
use crate::text::GREEN;

const INTERVAL: Duration = Duration::from_secs(30 * 60);

/// Looks for news until it is dropped.
pub struct NewsHandler {
    news: Arc<News>,
    task: JoinHandle<()>,
}

struct News {
    active: Mutex<HashMap<i64, NewsItem>>,
    branch: String,
    build: i32,
    first_check: AtomicBool,
}

impl NewsHandler {
    pub fn start(branch: &str, build: i32) -> Self {
        let news = Arc::new(News::new(branch, build));
        let checked = news.clone();
        let task = tokio::spawn(async move {
            let mut wait = Duration::ZERO;
            loop {
                tokio::time::sleep(wait).await;
                wait = checked.check().await.unwrap_or(INTERVAL).min(INTERVAL);
            }
        });
        Self { news, task }
    }

    /// Shows the known news with this action again.
    pub fn handle_news(&self, action: NewsItemAction) {
        let messages: Vec<String> = self
            .news
            .active
            .lock()
            .values()
            .filter(|item| item.actions.contains(&action))
            .map(NewsItem::message)
            .collect();
        for message in messages {
            self.news.show(&message, action);
        }
    }
}

impl Drop for NewsHandler {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl News {
    fn new(branch: &str, build: i32) -> Self {
        Self { active: Mutex::default(), branch: branch.to_owned(), build, first_check: AtomicBool::new(true) }
    }

    /// Fetches the news. Returns when an item asks to check again.
    async fn check(&self) -> Option<Duration> {
        let url = format!("{NEWS_OVERVIEW_URL}{NEWS_PROJECT_NAME}");
        // No connection isn't worth a word
        let items: Vec<serde_json::Value> = WebUtils::get_json(&url).await.ok()?;
        let mut next: Option<Duration> = None;
        for item in &items {
            match NewsItem::read(item) {
                Ok(Some(item)) => {
                    let again = self.add(item);
                    next = next.into_iter().chain(again).min();
                }
                Ok(None) => {}
                Err(error) => {
                    debug!("Error while reading news item: {error}");
                    return next;
                }
            }
        }
        self.first_check.store(false, Ordering::Relaxed);
        next
    }

    fn add(&self, item: NewsItem) -> Option<Duration> {
        let mut active = self.active.lock();
        if active.contains_key(&item.id) {
            if !item.active {
                active.remove(&item.id);
            }
            return None;
        }
        if !item.active {
            return None;
        }
        let mut check_again = None;
        match &item.data {
            NewsData::Announcement(data) if !data.is_affected(NEWS_PROJECT_NAME) => return None,
            NewsData::BuildSpecific(data) if !data.is_affected(&self.branch, self.build) => return None,
            NewsData::CheckAfter(at) => {
                let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as i64;
                check_again = Some(Duration::from_millis((now - at).max(0) as u64));
            }
            _ => {}
        }
        let (message, actions) = (item.message(), item.actions.clone());
        active.insert(item.id, item);
        drop(active);
        for action in actions {
            self.show(&message, action);
        }
        check_again
    }

    fn show(&self, message: &str, action: NewsItemAction) {
        match action {
            NewsItemAction::OnServerStarted if !self.first_check.load(Ordering::Relaxed) => {}
            NewsItemAction::OnServerStarted | NewsItemAction::BroadcastToConsole => info!("{message}"),
            // Java doesn't do it either: it happens before the permission level is known
            NewsItemAction::OnOperatorJoin => {}
            NewsItemAction::BroadcastToOperators => {
                let Some(geyser) = Geyser::try_instance() else { return };
                for player in geyser.session_manager().all_sessions() {
                    if player.op_permission_level() >= 2 {
                        player.send_message(&format!("{GREEN}{message}"));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn item(id: i64, active: bool, kind: &str, data: serde_json::Value) -> NewsItem {
        let json = json!({
            "id": id, "active": active, "type": kind, "data": data, "message": {"id": 4, "args": ["API"]},
            "actions": ["broadcast_to_console"], "url": "https://example.com"
        });
        NewsItem::read(&json).unwrap().unwrap()
    }

    #[test]
    fn keeps_what_affects_this_build_until_it_is_over() {
        let news = News::new("main", 5);
        let known = || {
            let mut known: Vec<i64> = news.active.lock().keys().copied().collect();
            known.sort();
            known
        };
        news.add(item(1, true, "announcement", json!({})));
        news.add(item(2, true, "announcement", json!({"excluding": ["geyser"]})));
        news.add(item(3, true, "build_specific", json!({"branch": "main", "affected_builds": {"gt": 4, "lt": 6}})));
        news.add(item(4, true, "build_specific", json!({"branch": "main", "affected_builds": {"gt": 5, "lt": 9}})));
        news.add(item(5, true, "build_specific", json!({"branch": "dev", "affected_builds": {"all": true}})));
        news.add(item(6, false, "announcement", json!({})));
        assert_eq!(known(), [1, 3]);
        news.add(item(1, false, "announcement", json!({})));
        assert_eq!(known(), [3]);
        assert!(news.add(item(7, true, "check_after", json!({"check_after": 0}))).is_some());
    }
}
