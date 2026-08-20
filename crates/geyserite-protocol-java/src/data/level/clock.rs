//! Clock network state - per-clock timekeeping data
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/level/ClockNetworkState.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/level/ClockNetworkState.java
//!
//! New in protocol 775 (26.1): `ClientboundSetTimePacket` now sends a `Map<Integer,
//! ClockNetworkState>` (`clockUpdates`, keyed by clock ID) instead of a single
//! `dayTime`/`tickDayTime` pair, as part of Minecraft's client-side clock rework.

/// State of a single clock, as broadcast in `ClientboundSetTimePacket.clockUpdates`.
///
/// Matches Java's `record ClockNetworkState(long totalTicks, float partialTick, float rate)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClockNetworkState {
    /// Total ticks elapsed for this clock
    pub total_ticks: i64,
    /// Partial tick (interpolation fraction) for smooth client-side rendering
    pub partial_tick: f32,
    /// Tick rate multiplier - 0.0 means the clock is not advancing
    pub rate: f32,
}
