//! What the server wants to know before it lets somebody into the game

use anyhow::{ensure, Result};
use bedrock_protocol_rs::packet::{ModalFormRequestPacket, TextPacket};
use geyserite_test_harness::client::{Client, Moment};

use crate::forms::Form;
use crate::live::{Live, GROUND};

/// A Bedrock client can't load the pack of a Java server. If the server insists on it, it has to
/// believe that the player has it, and the player isn't bothered.
pub async fn resource_packs(live: &Live) -> Result<()> {
    let has_it = "ACCEPTED, DOWNLOADED, SUCCESSFULLY_LOADED";
    for (kind, expected) in [("required", has_it), ("optional", "DECLINED")] {
        live.command("e2e forget Steve").await?;
        live.command(&format!("e2e pack Steve {kind}")).await?;
        let steve = live.join_at("Steve", 4700, 0).await?;
        answered(live, expected).await?;

        live.command("e2e forget Steve").await?;
        let since = steve.now();
        live.command(&format!("e2e pack Steve {kind}")).await?;
        live.server_says("e2e answers Steve", expected).await?;
        live.command("e2e remove-packs Steve").await?;
        // They still play, and nothing told them about it
        live.teleport(&steve, 4705, GROUND, 0).await?;
        answered(live, expected).await?;
        ensure!(steve.packets::<ModalFormRequestPacket>(Moment::START).is_empty(), "the {kind} pack shows a form");
        let texts: Vec<String> = steve.packets::<TextPacket>(since).into_iter().map(|it| it.message).collect();
        ensure!(texts.is_empty(), "Steve reads something about the {kind} pack: {texts:?}");
        steve.leave().await;
        live.nobody_is_online().await?;
    }
    Ok(())
}

pub async fn code_of_conduct(live: &Live) -> Result<()> {
    const TITLE: &str = "Server Code of Conduct";
    live.command("e2e forget Alex").await?;
    live.command("e2e conduct Alex Be nice to everybody").await?;

    let alex = live.join("Alex").await?;
    let form = Form::shown(&alex, Moment::START, TITLE).await?;
    ensure!(form.contains("Be nice to everybody"), "the form does not say what to accept: {form}");
    live.nobody_is_online().await?;
    form.close(&alex).await?;
    alex.until("they have to go", |state| state.ended.is_some()).await?;
    let reason = alex.state().ended.clone().unwrap_or_default();
    ensure!(reason.contains("Server requires accepting the Code of Conduct"), "Alex is told: {reason}");

    // Without the checkmark they are asked again, with it only when the text changes
    for (text, answer) in [
        ("Be nice to everybody", Some("[null,false]")),
        ("Be nice to everybody", Some("[null,true]")),
        ("Be nice to everybody", None),
        ("Be nice to pigs", Some("[null,false]")),
    ] {
        live.command(&format!("e2e conduct Alex {text}")).await?;
        let alex = live.join("Alex").await?;
        if let Some(answer) = answer {
            let form = Form::shown(&alex, Moment::START, TITLE).await?;
            ensure!(form.contains(text), "the form is not about \"{text}\": {form}");
            form.answer(&alex, answer).await?;
        }
        plays(live, &alex).await?;
        let forms = alex.packets::<ModalFormRequestPacket>(Moment::START).len();
        ensure!(forms == usize::from(answer.is_some()), "Alex got {forms} forms about \"{text}\"");
        alex.leave().await;
        live.nobody_is_online().await?;
    }
    live.command("e2e forget Alex").await?;
    Ok(())
}

pub async fn dialog(live: &Live) -> Result<()> {
    // It is a form with two buttons, as in Java. Closing it is a no
    for (answer, expected) in [(Some("0"), "e2e:yes"), (Some("1"), "e2e:no"), (None, "e2e:no")] {
        live.command("e2e forget Steve").await?;
        live.command("e2e dialog Steve").await?;
        let steve = live.join("Steve").await?;
        let form = Form::shown(&steve, Moment::START, "Ready?").await?;
        live.nobody_is_online().await?;
        match answer {
            Some(answer) => form.answer(&steve, answer).await?,
            None => form.close(&steve).await?,
        }
        plays(live, &steve).await?;
        answered(live, expected).await?;
        steve.leave().await;
        live.nobody_is_online().await?;
    }
    Ok(())
}

/// What Steve answered, and nothing else
async fn answered(live: &Live, expected: &str) -> Result<()> {
    let answers = live.command("e2e answers Steve").await?;
    ensure!(answers.trim() == expected, "Steve answered {answers} and not {expected}");
    Ok(())
}

/// They are in the world of the server and not in the empty one with the form.
async fn plays(live: &Live, client: &Client) -> Result<()> {
    live.server_says("list", client.name()).await?;
    live.teleport(client, 4800, GROUND, 0).await?;
    client.walk_to(4803.5, 0.5).await?;
    let position = format!("execute if entity @a[name={},x=4803,y={GROUND},z=0,dx=0,dy=1,dz=0]", client.name());
    live.server_says(&position, "Test passed").await
}
