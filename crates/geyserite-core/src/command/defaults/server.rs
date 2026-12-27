//! What runs Geyser.
//!
//! Ported from: org/geysermc/geyser/command/defaults/ListCommand.java
//! Ported from: org/geysermc/geyser/command/defaults/ReloadCommand.java
//! Ported from: org/geysermc/geyser/command/defaults/StopCommand.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/command/defaults

use geyserite_api::TriState;

use crate::command::GeyserCommand;
use crate::geyser::Geyser;

pub fn list() -> GeyserCommand {
    GeyserCommand::new("list", "geyser.commands.list.desc", "geyser.command.list", Some(TriState::NotSet), |context| {
        let sessions = Geyser::instance().session_manager().all_sessions();
        let names: Vec<String> = sessions.iter().map(|session| session.bedrock_username()).collect();
        context
            .source
            .send_locale_string("geyser.commands.list.message", &[&sessions.len().to_string(), &names.join(" ")]);
    })
}

pub fn reload() -> GeyserCommand {
    GeyserCommand::new(
        "reload",
        "geyser.commands.reload.desc",
        "geyser.command.reload",
        Some(TriState::NotSet),
        |context| {
            context.source.send_locale_string("geyser.commands.reload.message", &[]);
            tokio::spawn(async {
                let geyser = Geyser::instance();
                geyser.session_manager().disconnect_all("geyser.commands.reload.kick");
                if let Err(error) = geyser.reload().await {
                    tracing::error!("Could not reload: {error:#}");
                }
            });
        },
    )
}

pub fn stop() -> GeyserCommand {
    GeyserCommand::new("stop", "geyser.commands.stop.desc", "geyser.command.stop", Some(TriState::NotSet), |_| {
        Geyser::instance().bootstrap().stop();
    })
    .alias("shutdown")
}
