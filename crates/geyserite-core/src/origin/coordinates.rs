//! The coordinates that the player can read
//!
//! The client can only show where it thinks it is. While that is wrong, its own display is hidden, and the action bar
//! has the right ones. Everything else that is shown there comes first.
//!
//! No Java counterpart: Geyser always shows the client the real positions.

use bedrock_protocol_rs::packet::SetTitlePacket;

use super::Origin;
use crate::session::GeyserSession;

/// How long the text of somebody else stays. The client shows it for three seconds.
const WAIT: u64 = 60;
/// The text goes away after three seconds, so it has to come again before that
const REPEAT: u64 = 20;
/// No text more often than this
const MIN_INTERVAL: u64 = 4;

#[derive(Default)]
pub struct Coordinates {
    shown: Option<(i32, i32, i32)>,
    /// How many ticks ago
    shown_for: u64,
    waits_for: u64,
}

impl Coordinates {
    pub fn wait(&mut self) {
        self.waits_for = WAIT;
        self.shown = None;
    }

    /// Whether to show the position in this tick
    fn next(&mut self, position: (i32, i32, i32)) -> bool {
        self.shown_for += 1;
        if self.waits_for > 0 {
            self.waits_for -= 1;
            return false;
        }
        let interval = if self.shown == Some(position) { REPEAT } else { MIN_INTERVAL };
        if self.shown.is_some() && self.shown_for < interval {
            return false;
        }
        self.shown = Some(position);
        self.shown_for = 0;
        true
    }
}

pub fn tick(session: &GeyserSession, origin: &Origin) {
    let offset = origin.offset();
    if offset.is_none() || !session.is_spawned() || !session.preferences_cache().read().shows_coordinates() {
        return;
    }
    let position = offset.block(session.player_entity().position().block());
    if origin.state.lock().coordinates.next(position) {
        let (x, y, z) = position;
        session.send_packet(&SetTitlePacket::actionbar(format!("{x}, {y}, {z}")));
    }
}
