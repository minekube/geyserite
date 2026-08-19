//! Reliability-window tracking for received sequenced/reliable RakNet packets.
pub mod window;

pub struct Controller {
    pub window: window::ReliableWindow,
}
