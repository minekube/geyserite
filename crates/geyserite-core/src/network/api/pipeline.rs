//! The handlers of a channel, and the order they run in
//!
//! Ported from: org/geysermc/geyser/network/GeyserNetwork.java (MessageDefinition, order, anchorIndex)
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/GeyserNetwork.java

use std::cmp::Reverse;
use std::collections::HashSet;
use std::sync::Arc;

use geyserite_api::network::message::MessagePriority;
use geyserite_api::{ErasedHandler, MessageDirection, MessageFormat, NetworkChannel};

/// The handlers that one registration has for a channel
pub(super) struct Handler {
    pub channel: NetworkChannel,
    /// Missing for typed packet channels, which know it themselves
    pub format: Option<MessageFormat>,
    pub clientbound: Option<(MessagePriority, ErasedHandler)>,
    pub serverbound: Option<(MessagePriority, ErasedHandler)>,
    /// Who is to blame
    pub source: Option<String>,
    /// With the namespace of whoever registered it
    pub name: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

impl Handler {
    pub fn side(&self, direction: MessageDirection) -> Option<&(MessagePriority, ErasedHandler)> {
        match direction {
            MessageDirection::Clientbound => self.clientbound.as_ref(),
            MessageDirection::Serverbound => self.serverbound.as_ref(),
        }
    }

    fn priority(&self, direction: MessageDirection) -> i32 {
        self.side(direction).map_or(0, |(priority, _)| priority.value())
    }

    fn anchor(&self) -> Option<&str> {
        self.before.as_deref().or(self.after.as_deref())
    }

    /// Whether this is the one an anchor names: `namespace:tag`, or `namespace:*` for all of somebody
    fn is_named(&self, anchor: Option<&str>) -> bool {
        anchor.is_some_and(|anchor| match anchor.strip_suffix('*') {
            Some(namespace) if namespace.ends_with(':') => self.name.starts_with(namespace),
            _ => self.name == anchor,
        })
    }
}

/// The order of the handlers in one direction. Handlers without a side in this direction are in it,
/// too, as others may be placed next to them.
pub(super) fn order(
    channel: &NetworkChannel,
    handlers: &[Arc<Handler>],
    direction: MessageDirection,
    reported_anchors: &mut HashSet<String>,
) -> Arc<[Arc<Handler>]> {
    let (mut pending, mut ordered): (Vec<_>, Vec<_>) =
        handlers.iter().cloned().partition(|handler| handler.anchor().is_some());
    ordered.sort_by_key(|handler| Reverse(handler.priority(direction)));

    // Anchors can point at other anchored handlers, so place until nothing more resolves
    let mut progress = true;
    while progress {
        progress = false;
        let mut next = 0;
        while next < pending.len() {
            match anchor_index(next, &ordered, &pending) {
                Some(index) => {
                    ordered.insert(index, pending.remove(next));
                    progress = true;
                }
                None => next += 1,
            }
        }
    }

    // Missing anchors (e.g. the other extension isn't installed) and anchor loops fall back to priority
    for handler in pending {
        if reported_anchors.insert(format!("{} {}", channel.identifier(), handler.name)) {
            report_anchor(&handler);
        }
        let priority = handler.priority(direction);
        let index = ordered.iter().position(|other| priority > other.priority(direction));
        ordered.insert(index.unwrap_or(ordered.len()), handler);
    }
    ordered.into()
}

fn anchor_index(index: usize, ordered: &[Arc<Handler>], pending: &[Arc<Handler>]) -> Option<usize> {
    let (before, after) = (pending[index].before.as_deref(), pending[index].after.as_deref());
    // Wait until all handlers it is anchored to are placed, so "after x:*" really is after all of them
    let waits = pending
        .iter()
        .enumerate()
        .any(|(other, handler)| other != index && (handler.is_named(before) || handler.is_named(after)));
    if waits {
        return None;
    }
    ordered
        .iter()
        .position(|other| other.is_named(before))
        .or_else(|| ordered.iter().rposition(|other| other.is_named(after)).map(|last| last + 1))
}

fn report_anchor(handler: &Handler) {
    let anchor = handler.anchor().unwrap_or_default();
    let message = format!(
        "Handler '{}' on channel '{}' is placed {} '{anchor}', but no matching handler is registered, or the \
         anchors form a loop. Placing it by priority instead.",
        handler.name,
        handler.channel.identifier(),
        if handler.before.is_some() { "before" } else { "after" },
    );
    let namespace = handler.name.split(':').next().unwrap_or_default();
    if anchor.split(':').next() == Some(namespace) {
        tracing::warn!("{message} (source: '{namespace}')");
    } else {
        tracing::debug!("{message}");
    }
}
