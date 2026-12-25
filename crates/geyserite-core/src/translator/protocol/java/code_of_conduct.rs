//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaCodeOfConductTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaCodeOfConductTranslator.java

use geyserite_api::GeyserConnection;

use crate::geyser::Geyser;
use crate::session::cache::{FormResponse, FormValue};
use crate::session::{CustomFormElement, GeyserSession};
use crate::text::MinecraftLocale;
use crate::translator::PacketTranslator;

/// Java code of conduct packet
#[derive(Debug, Clone)]
pub struct ClientboundCodeOfConductPacket {
    /// The code of conduct text
    pub code_of_conduct: String,
}

pub struct JavaCodeOfConductTranslator;

impl PacketTranslator<ClientboundCodeOfConductPacket> for JavaCodeOfConductTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundCodeOfConductPacket) {
        if session.has_accepted_code_of_conduct() {
            return;
        }
        let geyser = Geyser::instance();
        let known = geyser
            .code_of_conduct()
            .is_some_and(|manager| manager.has_accepted(geyser.event_bus(), session, &packet.code_of_conduct));
        if known {
            session.accept_code_of_conduct();
        } else {
            show_code_of_conduct_form(session, packet.code_of_conduct);
        }
    }
}

fn show_code_of_conduct_form(session: &GeyserSession, code_of_conduct: String) {
    let locale = session.locale();
    let elements = [
        CustomFormElement::label(&code_of_conduct),
        CustomFormElement::toggle(&MinecraftLocale::get_locale_string("multiplayer.codeOfConduct.check", &locale), false),
    ];
    let title = MinecraftLocale::get_locale_string("multiplayer.codeOfConduct.title", &locale);

    let Some(session) = session.get_arc() else { return };
    let player = session.clone();
    session.send_custom_form_with_handler(
        &title,
        &elements,
        Some(Box::new(move |response| match response {
            FormResponse::CustomData(values) => {
                // The toggle only says whether to ask again next time
                if let Some(FormValue::Bool(true)) = values.get(1) {
                    let geyser = Geyser::instance();
                    if let Some(manager) = geyser.code_of_conduct() {
                        manager.save_accepted(geyser.event_bus(), &player, &code_of_conduct);
                    }
                }
                player.accept_code_of_conduct();
            }
            _ => player.disconnect(&MinecraftLocale::get_locale_string(
                "multiplayer.disconnect.code_of_conduct",
                &player.locale(),
            )),
        })),
    );
}
