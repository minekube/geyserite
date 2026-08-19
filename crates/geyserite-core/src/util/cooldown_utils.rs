//! Cooldown display utilities
//!
//! Ported from: org/geysermc/geyser/util/CooldownUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/CooldownUtils.java
//!
//! Manages sending a fake attack cooldown indicator to Bedrock clients,
//! as Bedrock doesn't natively support attack cooldown display.
//! Based on ViaRewind's implementation.
//!
//! NOTE: GeyserMC/Geyser@850d4deed ("Config V7") rewrote this class to be
//! tick-driven (`setCooldownHitTime`/`tickCooldown`/`clearCooldown`, called every
//! game tick) and to render the cooldown via the integrated resource pack's JSON UI
//! when active, instead of self-scheduling `SetTitlePacket` updates. That refactor
//! is NOT ported here - this file still implements the pre-850d4deed self-scheduling
//! title/actionbar approach. Only the config-facing rename (TITLE/ACTIONBAR ->
//! CROSSHAIR/HOTBAR) from that commit has been applied so the config schema matches
//! upstream.

use bedrock_protocol_rs::packet::{SetTitlePacket, TitleType};

use crate::session::cache::CooldownType;
use crate::session::GeyserSession;

/// Chat colors for the cooldown bar
mod chat_color {
    pub const DARK_GRAY: &str = "§8";
    pub const GRAY: &str = "§7";
}

/// Starts sending the fake cooldown to the Bedrock client.
///
/// This sends the initial cooldown display setup packets.
/// The full animated cooldown requires scheduled task support which will be
/// implemented when we have proper session Arc access in translators.
///
/// Based on CooldownUtils.sendCooldown() from Java Geyser.
pub fn send_cooldown(session: &GeyserSession) {
    use crate::config::CooldownType as ConfigCooldownType;
    use crate::geyser::Geyser;

    // Check if cooldown display is disabled in config
    let config = Geyser::instance().config();
    if config.gameplay.cooldown_type == ConfigCooldownType::Disabled {
        return;
    }

    let session_preference = session.preferences_cache().read().cooldown_preference();
    if session_preference == CooldownType::Disabled {
        return;
    }

    let attack_speed = session.attack_speed();
    if attack_speed == 0.0 || attack_speed > 20.0 {
        // 0.0 usually happens on login and causes issues with visuals
        // Anything above 20 means a plugin like OldCombatMechanics is being used
        return;
    }

    // Set the times to stay a bit with no fade in nor out
    let times_packet = SetTitlePacket {
        title_type: TitleType::Times,
        text: String::new(),
        fade_in_time: 0,
        stay_time: 1000,
        fade_out_time: 0,
        xuid: String::new(),
        platform_online_id: String::new(),
        filtered_title_text: String::new(),
    };
    session.send_packet(&times_packet);

    // Mark title times as incorrect (they need to be reset after cooldown)
    session.world_cache().mark_title_times_as_incorrect();

    // Actionbars don't need an empty title
    if session_preference == CooldownType::Crosshair {
        // Needs to be sent or no subtitle packet is recognized by the client
        let title_packet = SetTitlePacket {
            title_type: TitleType::Title,
            text: " ".to_string(),
            fade_in_time: 0,
            stay_time: 0,
            fade_out_time: 0,
            xuid: String::new(),
            platform_online_id: String::new(),
            filtered_title_text: String::new(),
        };
        session.send_packet(&title_packet);
    }

    // Record hit time for cooldown tracking
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    session.set_last_hit_time(now);

    // Send the initial cooldown bar (empty = just started)
    let title_type = if session_preference == CooldownType::Hotbar {
        TitleType::Actionbar
    } else {
        TitleType::Subtitle
    };

    let cooldown_packet = SetTitlePacket {
        title_type,
        text: get_title_text(0.0),
        fade_in_time: 0,
        stay_time: 0,
        fade_out_time: 0,
        xuid: String::new(),
        platform_online_id: String::new(),
        filtered_title_text: String::new(),
    };
    session.send_packet(&cooldown_packet);

    tracing::debug!(
        "Sent cooldown: attack_speed={}, preference={:?}",
        attack_speed,
        session_preference
    );

    // Schedule the animated cooldown updates
    // This spawns a background task that updates the progress bar until complete
    session.schedule_cooldown_animation();
}

/// Restrain a value to be between 0 and max.
#[allow(dead_code)]
fn restrain(x: f64, max: f64) -> f64 {
    if x < 0.0 {
        0.0
    } else {
        x.min(max)
    }
}

/// Generate the cooldown progress bar title.
///
/// Uses ˙ (dot above) characters to show progress.
fn get_title_text(cooldown: f64) -> String {
    // Build the progress bar: filled dots (dark gray) + remaining dots (gray)
    let dark_grey = (10.0 * cooldown).floor() as usize;
    let grey = 10 - dark_grey;

    let mut builder = String::with_capacity(40);
    builder.push_str(chat_color::DARK_GRAY);
    for _ in 0..dark_grey {
        builder.push('˙');
    }
    builder.push_str(chat_color::GRAY);
    for _ in 0..grey {
        builder.push('˙');
    }

    builder
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_restrain() {
        assert_eq!(restrain(-1.0, 1.0), 0.0);
        assert_eq!(restrain(0.5, 1.0), 0.5);
        assert_eq!(restrain(1.5, 1.0), 1.0);
    }

    #[test]
    fn test_chat_colors() {
        assert_eq!(chat_color::DARK_GRAY, "§8");
        assert_eq!(chat_color::GRAY, "§7");
    }

    #[test]
    fn test_get_title_text() {
        // At 0% progress, all dots should be gray
        let title = get_title_text(0.0);
        assert!(title.contains(chat_color::DARK_GRAY));
        assert!(title.contains(chat_color::GRAY));
        assert_eq!(title.matches('˙').count(), 10);

        // At 50% progress, half should be dark gray
        let title = get_title_text(0.5);
        assert!(title.contains(chat_color::DARK_GRAY));
        assert!(title.contains(chat_color::GRAY));
        assert_eq!(title.matches('˙').count(), 10);

        // At 100% progress, all should be dark gray
        let title = get_title_text(1.0);
        assert!(title.contains(chat_color::DARK_GRAY));
        assert_eq!(title.matches('˙').count(), 10);
    }
}
