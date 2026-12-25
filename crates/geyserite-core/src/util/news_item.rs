//! One item of the news API.
//!
//! Ported from: org/geysermc/floodgate/news/NewsItem.java
//! Ported from: org/geysermc/floodgate/news/NewsItemAction.java
//! Ported from: org/geysermc/floodgate/news/NewsItemMessage.java
//! Ported from: org/geysermc/floodgate/news/NewsType.java
//! Ported from: org/geysermc/floodgate/news/data/AnnouncementData.java
//! Ported from: org/geysermc/floodgate/news/data/BuildSpecificData.java
//! Ported from: org/geysermc/floodgate/news/data/CheckAfterData.java
//! Ported from: org/geysermc/floodgate/news/data/ItemData.java

use serde::Deserialize;
use serde_json::{Error, Value};

#[derive(Debug, Clone)]
pub struct NewsItem {
    pub id: i64,
    pub active: bool,
    pub data: NewsData,
    pub actions: Vec<NewsItemAction>,
    text: String,
    url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewsItemAction {
    OnServerStarted,
    OnOperatorJoin,
    BroadcastToConsole,
    BroadcastToOperators,
}

#[derive(Debug, Clone)]
pub enum NewsData {
    Announcement(Announcement),
    BuildSpecific(BuildSpecific),
    /// When to look for news again, in milliseconds since 1970.
    CheckAfter(i64),
    /// Geyser doesn't filter these.
    ConfigSpecific,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Announcement {
    including: Vec<String>,
    excluding: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BuildSpecific {
    branch: String,
    affected_builds: AffectedBuilds,
}

#[derive(Debug, Clone, Deserialize)]
struct AffectedBuilds {
    #[serde(default)]
    all: bool,
    #[serde(default)]
    gt: i32,
    #[serde(default)]
    lt: i32,
}

#[derive(Deserialize)]
struct Item {
    id: i64,
    active: bool,
    #[serde(rename = "type")]
    kind: String,
    data: Value,
    message: Message,
    actions: Vec<String>,
    url: String,
}

#[derive(Deserialize)]
struct Message {
    id: usize,
    args: Vec<Value>,
}

/// Each `{}` stands for an argument.
const MESSAGES: [&str; 7] = [
    "There is an update available for {}. The newest version is: {}",
    "There is an update available for {}. The newest version is: {}. Your version is quite old, updating is recommend.",
    "There is an update available for {}. The newest version is: {}. We highly recommend updating because some \
     important changes have been made.",
    "There is an update available for {}. The newest version is: {}. You are running an ancient version, updating is \
     recommended.",
    "The {} is temporarily going down for maintenance soon.",
    "The {} is temporarily going down for maintenance on {}.",
    "The {} is temporarily going down for maintenance on {}. The maintenance is expected to last till {}.",
];

impl NewsItem {
    /// Reads an item. It is `None` if it is of a type that came after this version.
    pub fn read(json: &Value) -> Result<Option<Self>, Error> {
        let item = Item::deserialize(json)?;
        let data = match item.kind.to_ascii_uppercase().as_str() {
            "ANNOUNCEMENT" => NewsData::Announcement(Deserialize::deserialize(&item.data)?),
            "BUILD_SPECIFIC" => NewsData::BuildSpecific(Deserialize::deserialize(&item.data)?),
            "CHECK_AFTER" => NewsData::CheckAfter(Deserialize::deserialize(&item.data["check_after"])?),
            "CONFIG_SPECIFIC" => NewsData::ConfigSpecific,
            _ => return Ok(None),
        };
        let actions = item.actions.iter().filter_map(|action| NewsItemAction::by_name(action)).collect();
        Ok(Some(Self { id: item.id, active: item.active, data, actions, text: item.message.text(), url: item.url }))
    }

    pub fn message(&self) -> String {
        format!("{} See {} for more information.", self.text, self.url)
    }
}

impl Message {
    fn text(&self) -> String {
        let Some(format) = MESSAGES.get(self.id) else {
            return "Received an unknown news message type. Please update".to_owned();
        };
        let mut text = (*format).to_owned();
        for argument in &self.args {
            let argument = argument.as_str().map_or_else(|| argument.to_string(), str::to_owned);
            text = text.replacen("{}", &argument, 1);
        }
        text
    }
}

impl NewsItemAction {
    fn by_name(name: &str) -> Option<Self> {
        Some(match name.to_ascii_uppercase().as_str() {
            "ON_SERVER_STARTED" => Self::OnServerStarted,
            "ON_OPERATOR_JOIN" => Self::OnOperatorJoin,
            "BROADCAST_TO_CONSOLE" => Self::BroadcastToConsole,
            "BROADCAST_TO_OPERATORS" => Self::BroadcastToOperators,
            _ => return None,
        })
    }
}

impl Announcement {
    pub fn is_affected(&self, project: &str) -> bool {
        let lists = |projects: &[String]| projects.iter().any(|listed| listed == project);
        !lists(&self.excluding) && (self.including.is_empty() || lists(&self.including))
    }
}

impl BuildSpecific {
    pub fn is_affected(&self, branch: &str, build: i32) -> bool {
        let builds = &self.affected_builds;
        self.branch == branch && (builds.all || build > builds.gt && build < builds.lt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fills_in_the_message() {
        let item = json!({
            "id": 3, "active": true, "type": "announcement", "data": {}, "url": "https://example.com",
            "message": {"id": 0, "args": ["Geyser", 12]}, "actions": ["broadcast_to_console", "something_new"]
        });
        let read = NewsItem::read(&item).unwrap().unwrap();
        assert_eq!(read.actions, [NewsItemAction::BroadcastToConsole]);
        assert_eq!(
            read.message(),
            "There is an update available for Geyser. The newest version is: 12 See https://example.com for more \
             information."
        );
        let mut unknown = item.clone();
        unknown["type"] = "from_the_future".into();
        assert!(NewsItem::read(&unknown).unwrap().is_none());
        unknown["type"] = "check_after".into();
        assert!(NewsItem::read(&unknown).is_err());
    }
}
