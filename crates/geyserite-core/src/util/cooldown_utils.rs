//! Cooldown display utilities
//!
//! Ported from: org/geysermc/geyser/util/CooldownUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/CooldownUtils.java
//!
//! Manages sending a fake attack cooldown indicator to Bedrock clients,
//! as Bedrock doesn't natively support attack cooldown display.
//! Based on ViaRewind's implementation.
//!
//! Matches upstream commit GeyserMC/Geyser@850d4deed ("Config V7"): tick-driven
//! (`set_cooldown_hit_time`/`tick_cooldown`/`clear_cooldown`, called every game tick via
//! `GeyserSession::tick`) instead of self-scheduling `SetTitlePacket` updates, and renders via
//! the integrated resource pack's JSON UI (`GeyserSession::send_json_ui_data`) when active. The
//! pre-850d4deed self-scheduling approach this file used to implement had a real bug beyond
//! just being architecturally different: `GeyserSession::schedule_cooldown_animation` spawned an
//! independent `tokio::spawn` task per hit that captured `attack_speed`/`last_hit_time` once and
//! never re-read them, so a second hit before the first animation finished spawned a second,
//! concurrently-running task racing the first to send conflicting title packets. The tick-driven
//! model re-reads session state fresh every tick from the single existing tick loop, which
//! doesn't have that failure mode.

use bedrock_protocol_rs::packet::{SetTitlePacket, TitleType};
use geyserite_protocol_java::packets::serverbound::GameMode;

use crate::session::cache::CooldownType;
use crate::session::GeyserSession;

/// Chat colors for the cooldown bar
mod chat_color {
    pub const DARK_GRAY: &str = "§8";
    pub const GRAY: &str = "§7";
}

/// Records the last-hit time for use when ticking the attack cooldown.
///
/// Ported from: `CooldownUtils.setCooldownHitTime`. Called whenever the player attacks
/// something (from the various translators that detect an attack).
pub fn set_cooldown_hit_time(session: &GeyserSession) {
    if session.preferences_cache().read().cooldown_preference() == CooldownType::Disabled {
        return;
    }
    let attack_speed = session.attack_speed();
    if attack_speed == 0.0 || attack_speed > 20.0 {
        // 0.0 usually happens on login and causes issues with visuals; anything above 20 means
        // a plugin like OldCombatMechanics is being used.
        return;
    }

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    session.set_last_hit_time(now);
}

/// Advances the attack cooldown display by one game tick.
///
/// Ported from: `CooldownUtils.tickCooldown`. Called every game tick from
/// `GeyserSession::tick`.
pub fn tick_cooldown(session: &GeyserSession) {
    if session.game_mode() == GameMode::Spectator.id() as u32 {
        return; // No attack indicator in spectator
    }

    let preference = session.preferences_cache().read().cooldown_preference();
    if preference == CooldownType::Disabled {
        return;
    }

    let attack_speed = session.attack_speed();
    if attack_speed == 0.0 || attack_speed > 20.0 {
        clear_cooldown(session); // Clear in the off chance there is something already displayed
        return;
    }

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    let time_since_hit = now - session.last_hit_time();
    let cooldown = compute_cooldown_fraction(
        time_since_hit,
        attack_speed,
        session.milliseconds_per_tick() as f64,
    );

    if cooldown < 1.0 {
        send_cooldown(session, preference, cooldown);
    } else if session.need_attack_cooldown_clear() {
        clear_cooldown(session);
    }
}

/// Pure decision logic for [`tick_cooldown`]'s progress calculation, split out so it's testable
/// without a full `GeyserSession`.
///
/// Ported from: `CooldownUtils.tickCooldown`'s `cooldown` computation -
/// `MathUtils.restrain(((double) time) * attackSpeed / (tickrateMultiplier * 1000.0), 1.0)`,
/// where `tickrateMultiplier = Math.max(session.getMillisecondsPerTick() / 50, 1.0)`.
fn compute_cooldown_fraction(time_since_hit_ms: i64, attack_speed: f64, milliseconds_per_tick: f64) -> f64 {
    let tickrate_multiplier = (milliseconds_per_tick / 50.0).max(1.0);
    restrain((time_since_hit_ms as f64) * attack_speed / (tickrate_multiplier * 1000.0), 1.0)
}

/// Sends the current cooldown progress to the Bedrock client.
///
/// Ported from: `CooldownUtils.sendCooldown`.
fn send_cooldown(session: &GeyserSession, preference: CooldownType, cooldown: f64) {
    if session.integrated_pack_active() {
        let value = if preference == CooldownType::Crosshair { "crs" } else { "htb" };
        session.send_json_ui_data("cooldown", &format!("{value}:{}", (cooldown * 16.0).round() as i64));
    } else {
        // They must be incorrect here for cooldown's sake.
        if !session.world_cache().title_times_need_reset() {
            // Set the times to stay a bit with no fade in nor out.
            session.send_packet(&SetTitlePacket {
                title_type: TitleType::Times,
                text: String::new(),
                fade_in_time: 0,
                stay_time: 1000,
                fade_out_time: 0,
                xuid: String::new(),
                platform_online_id: String::new(),
                filtered_title_text: String::new(),
            });
            session.world_cache().mark_title_times_as_incorrect();
        }

        // Actionbars don't need an empty title.
        if preference == CooldownType::Crosshair {
            // Needs to be sent or no subtitle packet is recognized by the client.
            session.send_packet(&SetTitlePacket {
                title_type: TitleType::Title,
                text: " ".to_string(),
                fade_in_time: 0,
                stay_time: 0,
                fade_out_time: 0,
                xuid: String::new(),
                platform_online_id: String::new(),
                filtered_title_text: String::new(),
            });
        }

        let title_type = if preference == CooldownType::Hotbar {
            TitleType::Actionbar
        } else {
            TitleType::Subtitle
        };
        session.send_packet(&SetTitlePacket {
            title_type,
            text: get_title_text(cooldown),
            fade_in_time: 0,
            stay_time: 0,
            fade_out_time: 0,
            xuid: String::new(),
            platform_online_id: String::new(),
            filtered_title_text: String::new(),
        });
    }

    session.set_need_attack_cooldown_clear(true);
}

/// Clears the attack cooldown display.
///
/// Ported from: `CooldownUtils.clearCooldown`.
pub fn clear_cooldown(session: &GeyserSession) {
    if session.integrated_pack_active() {
        session.send_json_ui_data("cooldown", "non");
    } else {
        session.send_packet(&SetTitlePacket {
            title_type: TitleType::Clear,
            text: " ".to_string(),
            fade_in_time: 0,
            stay_time: 0,
            fade_out_time: 0,
            xuid: String::new(),
            platform_online_id: String::new(),
            filtered_title_text: String::new(),
        });
    }

    session.set_need_attack_cooldown_clear(false);
}

/// Restrain a value to be between 0 and max.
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

    #[test]
    fn compute_cooldown_fraction_zero_at_time_of_hit() {
        // 4.0 attacks/sec, standard 50ms tick, no time has passed yet.
        assert_eq!(compute_cooldown_fraction(0, 4.0, 50.0), 0.0);
    }

    #[test]
    fn compute_cooldown_fraction_half_progress_at_half_the_swing_time() {
        // 1 attack/sec (1000ms full cooldown), standard tick rate - 500ms elapsed is 50%.
        assert_eq!(compute_cooldown_fraction(500, 1.0, 50.0), 0.5);
    }

    #[test]
    fn compute_cooldown_fraction_clamps_to_one_once_swing_completes() {
        // 4.0 attacks/sec (250ms full cooldown) - well past completion clamps to 1.0, matching
        // Java's MathUtils.restrain upper bound.
        assert_eq!(compute_cooldown_fraction(10_000, 4.0, 50.0), 1.0);
    }

    #[test]
    fn compute_cooldown_fraction_slower_tickrate_extends_the_cooldown() {
        // A slower server tick rate (100ms/tick = tickrate_multiplier 2.0) takes twice as long
        // in wall-clock time to reach the same progress as the standard 50ms tick.
        let standard = compute_cooldown_fraction(500, 1.0, 50.0);
        let slower_tickrate = compute_cooldown_fraction(500, 1.0, 100.0);
        assert!(slower_tickrate < standard);
        assert_eq!(slower_tickrate, 0.25);
    }
}
