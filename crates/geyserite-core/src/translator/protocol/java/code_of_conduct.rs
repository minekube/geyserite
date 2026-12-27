//! Java code of conduct translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaCodeOfConductTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaCodeOfConductTranslator.java

use geyserite_protocol_java::packets::clientbound::ClientboundCodeOfConductPacket;

use crate::geyser::Geyser;
use crate::session::form::Form;
use crate::session::GeyserSession;
use crate::telemetry::EndReason;
use crate::text::MinecraftLocale;
use crate::translator::PacketTranslator;

pub struct JavaCodeOfConductTranslator;

impl PacketTranslator<ClientboundCodeOfConductPacket> for JavaCodeOfConductTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundCodeOfConductPacket) {
        if session.has_accepted_code_of_conduct() {
            return;
        }
        if let (Some(geyser), Some(session)) = (Geyser::try_instance(), session.get_arc()) {
            if geyser.code_of_conduct().has_accepted(geyser.event_bus(), &session, &packet.content) {
                session.accept_code_of_conduct();
                return;
            }
        }
        show_form(session, packet.content);
    }
}

fn show_form(session: &GeyserSession, code_of_conduct: String) {
    session.prepare_for_configuration_form();
    let form = Form::custom("multiplayer.codeOfConduct.title")
        .translated(MinecraftLocale::get_locale_string, &session.locale())
        .label(&code_of_conduct)
        .toggle("multiplayer.codeOfConduct.check", false);
    session.send_form(form.on_values(move |session, values| {
        let Some(mut values) = values else {
            let reason =
                MinecraftLocale::get_locale_string("multiplayer.disconnect.code_of_conduct", &session.locale());
            session.telemetry().ends_because(EndReason::LoginDeclined);
            session.disconnect(&reason);
            return;
        };
        // The box is about not showing it again. The player accepts it by sending the form.
        if values.next_toggle() {
            if let Some(geyser) = Geyser::try_instance() {
                geyser.code_of_conduct().save_accepted(geyser.event_bus(), session, &code_of_conduct);
            }
        }
        session.accept_code_of_conduct();
    }));
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::{ModalFormRequestPacket, ModalFormResponsePacket};

    use super::*;

    async fn answer(response: Option<&str>) -> std::sync::Arc<GeyserSession> {
        let session = GeyserSession::shared_for_test().await;
        session.set_upstream_initialized(true);
        let packet = ClientboundCodeOfConductPacket { content: "Be nice!".to_string() };
        JavaCodeOfConductTranslator.translate(&session, packet);
        let form = session.take_sent::<ModalFormRequestPacket>().pop().unwrap();
        assert!(form.form_data.contains("Be nice!"));
        assert!(session.sent_spawn_packet());
        let form_data = response.map(str::to_string);
        let packet = ModalFormResponsePacket { form_id: form.form_id, form_data, cancel_reason: None };
        session.form_cache().handle_response(&session, &packet);
        session
    }

    #[tokio::test]
    async fn sending_the_form_accepts_it_and_closing_it_does_not() {
        assert!(answer(Some("[null,false]")).await.has_accepted_code_of_conduct());
        let session = answer(None).await;
        assert!(!session.has_accepted_code_of_conduct());
        assert!(session.is_closed());
    }
}
