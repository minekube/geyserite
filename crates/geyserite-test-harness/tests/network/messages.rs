//! Plugin messages of the servers, which go through Velocity or Gate. Some are for the client, some
//! for the proxy in between.

use anyhow::{ensure, Result};
use bedrock_protocol_rs::packet::{ModalFormRequestPacket, ModalFormResponsePacket, SetTimePacket, TransferPacket};
use geyserite_test_harness::client::Client;

use crate::stage::{Server, Stage};

const FORM: &str = "floodgate:form";
/// Paper's name for `bungeecord:main`
const BUNGEE: &str = "BungeeCord";

/// Each server knows after a switch, too, that it can talk to the Floodgate of the player.
pub async fn of_floodgate(stage: &Stage) -> Result<()> {
    let steve = stage.join("Steve").await?;
    for on in [Server::One, Server::Two, Server::One] {
        if on != Server::One || crate::stage::below(&steve.state()) != Some(on.ground()) {
            stage.switch(&steve, on).await?;
        }
        let title = format!("Form of {}", on.name());
        let form =
            format!(r#"{{"type":"form","title":"{title}","content":"","buttons":[{{"text":"a"}},{{"text":"b"}}]}}"#);
        // The first bit of the ID says that Velocity's Floodgate sent it, so a server never sets it
        for (id, answer) in [([0, 5], Some("1")), ([0x7f, 0xff], None)] {
            let since = steve.now();
            send(stage, on, &steve, FORM, &[&[0][..], &id, form.as_bytes()].concat()).await?;
            let shown: ModalFormRequestPacket = steve
                .packet(since, "they see the form", |it: &ModalFormRequestPacket| it.form_data.contains(&title))
                .await?;
            let form_data = answer.map(str::to_owned);
            steve.send(&ModalFormResponsePacket { form_id: shown.form_id, form_data, cancel_reason: None }).await?;
            let expected = [&id[..], answer.unwrap_or_default().as_bytes()].concat();
            if stage.front.has_uuids_of_floodgate() {
                stage.says(on, &received(stage, &steve), &format!("{FORM}={}", hex(&expected))).await?;
            }
        }

        let since = steve.now();
        // The packet with the time, which is 1000
        send(stage, on, &steve, "floodgate:packet", &[10, 0xd0, 0x0f]).await?;
        steve.packet(since, "they get the packet", |it: &SetTimePacket| it.time == 1000).await?;
    }
    let since = steve.now();
    send(stage, Server::One, &steve, "floodgate:transfer", b"\x00\x00\x4a\xbdother.example").await?;
    let to: TransferPacket = steve.packet(since, "they are sent to another Bedrock server", |_| true).await?;
    ensure!((to.address.as_str(), to.port) == ("other.example", 19133), "they are sent to {}:{}", to.address, to.port);
    steve.leave().await;
    Ok(())
}

/// Plugins of the servers ask the proxy to send somebody to another server.
pub async fn of_the_proxy(stage: &Stage) -> Result<()> {
    let steve = stage.join("Steve").await?;
    for on in [Server::One, Server::Two, Server::One, Server::Two] {
        send(stage, on, &steve, BUNGEE, &utf(&["GetServer"])).await?;
        let answer = format!("{BUNGEE}={}", hex(&utf(&["GetServer", on.name()])));
        stage.says(on, &received(stage, &steve), &answer).await?;
        send(stage, on, &steve, BUNGEE, &utf(&["Connect", on.other().name()])).await?;
        stage.arrives(&steve, on.other()).await?;
    }
    steve.leave().await;
    Ok(())
}

fn received(stage: &Stage, client: &Client) -> String {
    format!("received-messages {}", stage.name(client))
}

async fn send(stage: &Stage, on: Server, client: &Client, channel: &str, message: &[u8]) -> Result<()> {
    // The client may register its channels a moment after it is there
    stage.says(on, &format!("send-message {} {channel} {}", stage.name(client), hex(message)), "Sent").await
}

fn hex(data: &[u8]) -> String {
    data.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Texts as Java's `DataOutput` writes them
fn utf(texts: &[&str]) -> Vec<u8> {
    texts.iter().flat_map(|text| [&(text.len() as u16).to_be_bytes(), text.as_bytes()].concat()).collect()
}
