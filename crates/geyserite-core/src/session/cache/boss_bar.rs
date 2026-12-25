//! Boss bars
//!
//! Ported from: org/geysermc/geyser/session/cache/BossBar.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/BossBar.java

use std::collections::HashMap;

use bedrock_protocol_rs::packet::{AddEntityPacket, BossEventAction, BossEventPacket, RemoveEntityPacket};
use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};
use parking_lot::Mutex;
use uuid::Uuid;

use crate::session::GeyserSession;
use crate::translator::text::convert_message;

const MAX_TITLE_LENGTH: usize = 256;

#[derive(Debug)]
pub struct BossBar {
    entity_id: u64,
    /// A component in JSON
    title: String,
    health: f32,
    color: u32,
}

impl BossBar {
    pub fn new(entity_id: u64, title: String, health: f32, color: u32) -> Self {
        Self { entity_id, title, health, color }
    }

    fn send(&self, session: &GeyserSession, action: BossEventAction, values: BossEventPacket) {
        let boss_unique_entity_id = self.entity_id as i64;
        session.send_packet(&BossEventPacket { boss_unique_entity_id, action, ..values });
    }

    fn add(&self, session: &GeyserSession) {
        self.add_entity(session);
        self.show(session);
    }

    fn show(&self, session: &GeyserSession) {
        let values = BossEventPacket {
            title: bedrock_title(&self.title, &session.locale()),
            health_percentage: self.health,
            color: self.color,
            overlay: 1,
            ..Default::default()
        };
        self.send(session, BossEventAction::Create, values);
    }

    pub fn update_title(&mut self, session: &GeyserSession, title: String) {
        self.title = title;
        let title = bedrock_title(&self.title, &session.locale());
        self.send(session, BossEventAction::UpdateName, BossEventPacket { title, ..Default::default() });
    }

    pub fn update_health(&mut self, session: &GeyserSession, health: f32) {
        self.health = health;
        let values = BossEventPacket { health_percentage: health, ..Default::default() };
        self.send(session, BossEventAction::UpdatePercentage, values);
    }

    pub fn update_color(&mut self, session: &GeyserSession, color: u32) {
        self.color = color;
        self.send(session, BossEventAction::UpdateStyle, BossEventPacket { color, ..Default::default() });
    }

    fn remove(&self, session: &GeyserSession) {
        self.send(session, BossEventAction::Remove, BossEventPacket::default());
        session.send_packet(&RemoveEntityPacket::new(self.entity_id as i64));
    }

    /// Bedrock still needs an entity to display the boss bar, just like 1.8, but it doesn't care
    /// about which entity
    fn add_entity(&self, session: &GeyserSession) {
        let position = session.player_entity().base().position();
        let mut packet = AddEntityPacket::new(self.entity_id as i64, self.entity_id, "minecraft:creeper")
            .with_position(position.x, position.y - 10.0, position.z);
        packet.entity_type = 33;
        for size in [entity_data_id::SCALE, entity_data_id::WIDTH, entity_data_id::HEIGHT] {
            packet.metadata.set(size, EntityDataValue::Float(0.0));
        }
        session.send_packet(&packet);
    }
}

/// Bedrock inserts arguments into the title twice, so a percent sign is needed four times
fn bedrock_title(title: &str, locale: &str) -> String {
    let title = convert_message(title, locale).replace('%', "%%%%");
    if title.encode_utf16().count() <= MAX_TITLE_LENGTH {
        return title;
    }
    tracing::debug!("Bossbar with a length higher than {MAX_TITLE_LENGTH}! Limiting length.");
    let mut length = 0;
    let fitting = title.chars().take_while(|c| {
        length += c.len_utf16();
        length <= MAX_TITLE_LENGTH - 3
    });
    fitting.chain("...".chars()).collect()
}

/// The boss bars that Java shows
///
/// Ported from: `EntityCache.bossBars`
#[derive(Default)]
pub struct BossBarCache {
    boss_bars: Mutex<HashMap<Uuid, BossBar>>,
}

impl BossBarCache {
    pub fn add(&self, session: &GeyserSession, uuid: Uuid, boss_bar: BossBar) {
        let mut boss_bars = self.boss_bars.lock();
        boss_bar.add(session);
        boss_bars.insert(uuid, boss_bar);
    }

    pub fn update(&self, uuid: Uuid, update: impl FnOnce(&mut BossBar)) {
        if let Some(boss_bar) = self.boss_bars.lock().get_mut(&uuid) {
            update(boss_bar);
        }
    }

    pub fn remove(&self, session: &GeyserSession, uuid: Uuid) {
        if let Some(boss_bar) = self.boss_bars.lock().remove(&uuid) {
            boss_bar.remove(session);
        }
    }

    /// Shows all of them again, for when Bedrock forgot them
    pub fn update_all(&self, session: &GeyserSession) {
        self.boss_bars.lock().values().for_each(|boss_bar| boss_bar.show(session));
    }

    pub fn remove_all(&self, session: &GeyserSession) {
        self.boss_bars.lock().drain().for_each(|(_, boss_bar)| boss_bar.remove(session));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_are_escaped_and_limited() {
        assert_eq!(bedrock_title(r#"{"text":"Boss 50%"}"#, "en_us"), "§rBoss 50%%%%");
        assert_eq!(bedrock_title(&"a".repeat(254), "en_us"), format!("§r{}", "a".repeat(254)));
        assert_eq!(bedrock_title(&"a".repeat(255), "en_us"), format!("§r{}...", "a".repeat(251)));
        // An emoji counts as two and can't be cut in half
        let title = format!("{}😀😀😀", "a".repeat(250));
        assert_eq!(bedrock_title(&title, "en_us"), format!("§r{}...", "a".repeat(250)));
    }
}
