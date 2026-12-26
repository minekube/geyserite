//! The forms that a player has open or gets as soon as possible
//!
//! Ported from: org/geysermc/geyser/session/cache/FormCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/FormCache.java

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::Duration;

use bedrock_protocol_rs::packet::{ClientboundCloseFormPacket, ModalFormRequestPacket, ModalFormResponsePacket};
use parking_lot::Mutex;
use tokio::time::Instant;

use crate::session::form::Form;
use crate::session::GeyserSession;

/// It must be negative, so that the answer isn't taken for the one to a keep alive packet
const MAGIC_FORM_IMAGE_HACK_TIMESTAMP: i64 = -1234567890;

/// How often a client can ask for the settings
const SETTINGS_REQUEST_COOLDOWN: Duration = Duration::from_secs(1);
/// How often the client gets its forms again because it closed a container
const CONTAINER_CLOSE_RESEND_COOLDOWN: Duration = Duration::from_millis(500);

#[derive(Default)]
struct Forms {
    next_id: u32,
    open: BTreeMap<u32, Form>,
}

#[derive(Default)]
pub struct FormCache {
    forms: Mutex<Forms>,
    last_settings_request: Mutex<Option<Instant>>,
    last_container_close_resend: Mutex<Option<Instant>>,
}

impl FormCache {
    /// Whether there is a form to show, which can be one that still waits for an inventory to close
    pub fn has_form_open(&self) -> bool {
        !self.forms.lock().open.is_empty()
    }

    pub fn add_form(&self, form: Form) -> u32 {
        let mut forms = self.forms.lock();
        let id = forms.next_id;
        forms.next_id += 1;
        forms.open.insert(id, form);
        id
    }

    fn send_form(session: &GeyserSession, form_id: u32, form_data: String, simple: bool) {
        session.send_packet(&ModalFormRequestPacket { form_id, form_data });
        if simple {
            // Images of buttons only show up after something else on the screen changed. The client
            // has the form when it answers this, half a second later it can load the images.
            session.schedule_in_event_loop(Duration::from_millis(500), |session| {
                session.send_network_latency_stack_packet(MAGIC_FORM_IMAGE_HACK_TIMESTAMP, false, |session| {
                    session.schedule_url_image_fix();
                });
            });
        }
    }

    /// Whether the settings can be built for a request now
    pub fn allow_settings_request(&self) -> bool {
        is_over(&self.last_settings_request, SETTINGS_REQUEST_COOLDOWN)
    }

    /// Sends the forms again after the client closed a container, which would have hidden them
    pub fn resend_after_container_close(&self, session: &GeyserSession) {
        if self.has_form_open() && is_over(&self.last_container_close_resend, CONTAINER_CLOSE_RESEND_COOLDOWN) {
            self.resend_all_forms(session);
        }
    }

    pub fn resend_all_forms(&self, session: &GeyserSession) {
        let forms: Vec<_> =
            self.forms.lock().open.iter().map(|(id, form)| (*id, form.json(), form.is_simple())).collect();
        for (id, data, simple) in forms {
            Self::send_form(session, id, data, simple);
        }
    }

    pub fn handle_response(&self, session: &GeyserSession, packet: &ModalFormResponsePacket) {
        let form = self.forms.lock().open.remove(&packet.form_id);
        if let Some(form) = form {
            respond(session, form, packet.form_data.as_deref().unwrap_or_default(), "processing form response");
        }
    }

    /// Forgets the forms without telling anybody
    pub fn clear(&self) {
        // The handlers may do something when they are dropped, so not while this is locked
        let forms = std::mem::take(&mut self.forms.lock().open);
        drop(forms);
    }

    pub fn close_forms(&self, session: &GeyserSession) {
        // Taken out first, because a handler can already send the next form
        let forms = std::mem::take(&mut self.forms.lock().open);
        if forms.is_empty() {
            return;
        }
        session.send_packet(&ClientboundCloseFormPacket);
        for form in forms.into_values() {
            respond(session, form, "", "closing form");
        }
    }
}

/// Whether the cooldown is over. A new one begins then.
fn is_over(last: &Mutex<Option<Instant>>, cooldown: Duration) -> bool {
    let mut last = last.lock();
    let is_over = last.is_none_or(|last| last.elapsed() >= cooldown);
    if is_over {
        *last = Some(Instant::now());
    }
    is_over
}

fn respond(session: &GeyserSession, form: Form, response: &str, doing: &str) {
    let Some(session) = session.get_arc() else {
        return;
    };
    // The panic hook logs what happened
    if catch_unwind(AssertUnwindSafe(|| form.respond(&session, response))).is_err() {
        tracing::error!("Error while {doing}!");
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use bedrock_protocol_rs::packet::{NetworkStackLatencyPacket, UpdateAttributesPacket};

    use super::*;

    type Log = Arc<Mutex<Vec<(&'static str, Option<usize>)>>>;

    /// A form that writes down when it is answered
    fn form(name: &'static str, log: &Log) -> Form {
        let log = log.clone();
        Form::simple(name).button("ok").on_button(move |_, button| log.lock().push((name, button)))
    }

    fn click(form_id: u32) -> ModalFormResponsePacket {
        ModalFormResponsePacket { form_id, form_data: Some("0".to_string()), cancel_reason: None }
    }

    #[tokio::test]
    async fn an_answer_counts_once_and_only_for_its_form() {
        let session = GeyserSession::shared_for_test().await;
        let log = Arc::default();
        let cache = FormCache::default();
        assert!(!cache.has_form_open());
        assert_eq!(cache.add_form(form("first", &log)), 0);
        assert_eq!(cache.add_form(form("second", &log)), 1);
        for id in [1, 1, 7] {
            cache.handle_response(&session, &click(id));
        }
        assert_eq!(*log.lock(), [("second", Some(0))]);
        assert!(cache.has_form_open());
    }

    #[tokio::test]
    async fn closing_tells_every_form_and_keeps_the_one_a_handler_sends() {
        let session = GeyserSession::shared_for_test().await;
        let cache = session.form_cache();
        let log = Arc::default();
        cache.add_form(Form::simple("next").on_button({
            let next = form("sent by a handler", &log);
            move |session, _| {
                session.form_cache().add_form(next);
            }
        }));
        cache.add_form(Form::simple("broken").on_button(|_, _| panic!("a bug in a handler")));
        cache.add_form(form("last", &log));

        cache.close_forms(&session);
        assert_eq!(session.take_sent::<ClientboundCloseFormPacket>().len(), 1);
        assert_eq!(*log.lock(), [("last", None)]);
        cache.handle_response(&session, &click(3));
        assert_eq!(log.lock()[1], ("sent by a handler", Some(0)));

        cache.close_forms(&session);
        assert!(session.take_sent::<ClientboundCloseFormPacket>().is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn closed_containers_show_the_forms_at_most_twice_a_second() {
        let session = GeyserSession::shared_for_test().await;
        let cache = session.form_cache();
        let resend = || {
            cache.resend_after_container_close(&session);
            session.take_sent::<ModalFormRequestPacket>().len()
        };
        assert_eq!(resend(), 0);
        cache.add_form(Form::custom("shown again"));
        assert_eq!((resend(), resend()), (1, 0));
        tokio::time::advance(CONTAINER_CLOSE_RESEND_COOLDOWN).await;
        assert_eq!(resend(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn images_of_buttons_are_loaded_after_the_client_has_the_form() {
        let session = GeyserSession::shared_for_test().await;
        let cache = session.form_cache();
        cache.add_form(Form::simple("images"));
        cache.add_form(Form::custom("no images"));
        cache.resend_all_forms(&session);
        let sent = session.take_sent::<ModalFormRequestPacket>();
        assert_eq!(sent.iter().map(|packet| packet.form_id).collect::<Vec<_>>(), [0, 1]);

        let sent = session.wait_for_sent::<NetworkStackLatencyPacket>().await;
        assert_eq!(sent.timestamp, MAGIC_FORM_IMAGE_HACK_TIMESTAMP);

        let answer = session.poll_latency_ping().unwrap();
        answer(&session);
        assert!(session.take_sent::<UpdateAttributesPacket>().is_empty());
        let sent = session.wait_for_sent::<UpdateAttributesPacket>().await;
        assert_eq!(sent.attributes[0].name, "minecraft:player.level");
        // The custom form has no images to load
        assert!(session.take_sent::<NetworkStackLatencyPacket>().is_empty());
    }
}
