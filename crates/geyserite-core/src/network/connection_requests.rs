//! Asks extensions whether a client may connect, before it has a session.
//!
//! Ported from: org/geysermc/geyser/network/ConnectionRequests.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/ConnectionRequests.java

use std::net::SocketAddr;

use geyserite_api::EventBus;
use tracing::debug;

use crate::event::ConnectionRequestEvent;
use crate::geyser::Geyser;
use crate::text::GeyserLocale;

/// Whether `client` may connect. `proxy` forwarded it, and `source` says how the transport learned
/// the address where there is more than one way.
pub(super) fn accept(geyser: &Geyser, client: SocketAddr, proxy: Option<SocketAddr>, source: Option<&str>) -> bool {
    let privacy_policy = geyser.privacy_policy();
    let mut event = ConnectionRequestEvent::new(client, proxy);
    geyser.event_bus().fire(&mut event);
    if event.is_cancelled() {
        debug!("Connection request from {} was cancelled using the API!", privacy_policy.address(client));
        return false;
    }
    let via = proxy.map(|proxy| format!("via {}", privacy_policy.address(proxy)));
    let detail: Vec<&str> = source.into_iter().chain(via.as_deref()).collect();
    let detail = if detail.is_empty() { String::new() } else { format!(" ({})", detail.join(" ")) };
    let client = privacy_policy.address(client).to_string();
    debug!("{}{detail}", GeyserLocale::get_locale_string_log_args("geyser.network.attempt_connect", &[&client]));
    true
}
