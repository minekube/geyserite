//! Tells `geyserite --health` and `geyserite-health` how to see that players can join.
//!
//! No Java counterpart: Geyser has no such command.

use std::path::Path;

pub use geyserite_health::check;
pub(crate) use geyserite_health::Probe;

/// Keeps `probe` for [`check`], or that nobody can join.
pub(crate) fn announce(folder: &Path, probe: Option<Probe>) {
    if let Err(error) = geyserite_health::announce(folder, probe) {
        let file = geyserite_health::file(folder);
        tracing::warn!("The health check will fail, as {} could not be written: {error}", file.display());
    }
}
