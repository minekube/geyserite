//! Logs in to a Java server without a Bedrock client and decodes everything it sends
//!
//! Usage: cargo run -p geyserite-core --example java_login_probe -- HOST:PORT NAME [SECONDS]
//!
//! For a server that checks accounts, set JAVA_ACCESS_TOKEN and JAVA_PROFILE_ID, the undashed
//! UUID of the account. Fails if the login does or if a packet could not be decoded completely.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, ensure, Result};
use bytes::{Bytes, BytesMut};
use geyserite_core::auth::{JavaAccount, SessionService};
use geyserite_core::network::DownstreamSession;
use geyserite_protocol_java::client_login::ClientLogin;
use geyserite_protocol_java::minecraft_codec::{MINECRAFT_CODEC, PROTOCOL_VERSION};
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::packets::clientbound::*;
use geyserite_protocol_java::packets::handshake::ClientIntentionPacket;
use geyserite_protocol_java::packets::login::*;
use geyserite_protocol_java::packets::serverbound::*;
use geyserite_protocol_java::{recv_raw_standalone, JavaProtocolError, MinecraftPacket, ProtocolState};
use uuid::Uuid;

fn read<T: MinecraftPacket>(state: ProtocolState, id: i32, data: &Bytes) -> Option<T> {
    let expected = MINECRAFT_CODEC.get_registry(state)?.get_clientbound_id::<T>()?;
    if id == expected { T::deserialize(&mut data.clone()).ok() } else { None }
}

fn send<T: MinecraftPacket>(server: &DownstreamSession, packet: &T) -> Result<()> {
    let state = server.state_sync();
    let id = MINECRAFT_CODEC
        .get_registry(state)
        .and_then(|registry| registry.get_serverbound_id::<T>())
        .ok_or_else(|| anyhow!("{} is no packet of {state:?}", std::any::type_name::<T>()))?;
    let mut data = BytesMut::new();
    packet.serialize(&mut data);
    Ok(server.send_packet(&RawPacket::new(id, data.freeze()))?)
}

/// Decodes the packet as the server means it: nothing may be left over
fn check(state: ProtocolState, id: i32, data: &Bytes) -> (String, Result<()>) {
    let Some(definition) = MINECRAFT_CODEC
        .get_registry(state)
        .and_then(|registry| registry.get_clientbound_definition(id))
    else {
        return (format!("{state:?} unknown {id}"), Err(anyhow!("no such packet")));
    };
    let name = definition.name().rsplit("::").next().unwrap_or_default();
    let mut data = data.clone();
    let result = match definition.new_instance(&mut data) {
        Err(error) => Err(error.into()),
        Ok(_) if data.is_empty() => Ok(()),
        Ok(_) => Err(anyhow!("{} bytes are left over", data.len())),
    };
    (format!("{state:?} {name}"), result)
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [address, name, rest @ ..] = &args[..] else { bail!("usage: HOST:PORT NAME [SECONDS]") };
    let duration = Duration::from_secs(rest.first().map_or(Ok(10), |seconds| seconds.parse())?);
    let account = match (std::env::var("JAVA_ACCESS_TOKEN"), std::env::var("JAVA_PROFILE_ID")) {
        (Ok(access_token), Ok(id)) => Some(JavaAccount { profile_id: Uuid::parse_str(&id)?, access_token }),
        _ => None,
    };
    let address = tokio::net::lookup_host(address).await?.next().ok_or_else(|| anyhow!("unknown host"))?;

    #[cfg(not(feature = "packet-capture"))]
    let server = DownstreamSession::connect(address, None).await?;
    #[cfg(feature = "packet-capture")]
    let server = DownstreamSession::connect(address, std::sync::Weak::new(), None).await?;
    let (mut reader, mut codec, mut buffer, connected) =
        server.take_recv_components().await.ok_or_else(|| anyhow!("not connected"))?;

    let handshake = ClientIntentionPacket::login(PROTOCOL_VERSION, address.ip().to_string(), address.port());
    let mut data = BytesMut::new();
    handshake.encode(&mut data);
    server.send_packet(&RawPacket::new(0, data.freeze()))?;
    server.set_state_sync(ProtocolState::Login);
    let id = account.as_ref().map_or(Uuid::nil(), |account| account.profile_id);
    send(&server, &ServerboundLoginHelloPacket::new(name.clone(), id))?;

    let mut login = ClientLogin::new(name.clone());
    let mut packets: BTreeMap<String, usize> = BTreeMap::new();
    let mut failures: BTreeMap<String, String> = BTreeMap::new();
    let end = Instant::now() + duration;
    let mut goodbye = None;
    while Instant::now() < end {
        let packet = match recv_raw_standalone(&mut reader, &mut codec, &mut buffer, &connected).await {
            Ok(Some(packet)) => packet,
            Ok(None) => continue,
            Err(JavaProtocolError::ConnectionClosed) => break,
            Err(error) => return Err(error.into()),
        };
        let (state, id, data) = (server.state_sync(), packet.id, packet.data);
        let (packet_name, result) = check(state, id, &data);
        if let Err(error) = result {
            failures.entry(packet_name.clone()).or_insert_with(|| error.to_string());
        }
        *packets.entry(packet_name).or_default() += 1;

        match state {
            ProtocolState::Login => {
                if let Some(packet) = read::<ClientboundLoginDisconnectPacket>(state, id, &data) {
                    bail!("the server refused the login: {}", packet.reason);
                } else if let Some(packet) = read::<ClientboundKeyPacket>(state, id, &data) {
                    println!("encryption requested, authentication: {}", packet.should_authenticate);
                    let answer = login.key(packet)?;
                    if let Some(server_id) = answer.session_server_id {
                        let account = account.as_ref().ok_or_else(|| anyhow!("the server wants an account"))?;
                        SessionService::default().join_server(account, &server_id).await?;
                    }
                    server.send_packet(&answer.packet)?;
                } else if let Some(packet) = read::<ClientboundSetupCompressionPacket>(state, id, &data) {
                    println!("compression from {} bytes on", packet.threshold);
                    login.setup_compression(packet.threshold);
                } else if let Some(packet) = read::<ClientboundApplyOptionsPacket>(state, id, &data) {
                    println!("ApplyOptions {:?}", packet.options);
                    let answer = login.apply_options(packet.options)?;
                    server.send_packet(&answer.packet)?;
                    codec.apply(&answer.settings);
                } else if let Some(packet) = read::<ClientboundLoginFinishedPacket>(state, id, &data) {
                    println!("LoginFinished {:?}, encrypted before: {}", packet.options, codec.is_encryption_enabled());
                    let answer = login.finished(packet.options)?;
                    server.send_login_finished_configuration(&answer.packet, "en_us".to_string(), 4)?;
                    codec.apply(&answer.settings);
                }
            }
            ProtocolState::Configuration => {
                if read::<ClientboundSelectKnownPacksPacket>(state, id, &data).is_some() {
                    // Without known packs the server sends all of its registries
                    send(&server, &ServerboundSelectKnownPacksPacket { known_packs: Vec::new() })?;
                } else if let Some(packet) = read::<ClientboundKeepAlivePacket>(state, id, &data) {
                    send(&server, &ServerboundKeepAlivePacket::new(packet.id))?;
                } else if let Some(packet) = read::<ClientboundPingPacket>(state, id, &data) {
                    send(&server, &ServerboundPongPacket::new(packet.id))?;
                } else if let Some(packet) = read::<ClientboundDisconnectPacket>(state, id, &data) {
                    bail!("disconnected in the configuration: {}", packet.reason);
                } else if read::<ClientboundFinishConfigurationPacket>(state, id, &data).is_some() {
                    send(&server, &ServerboundFinishConfigurationPacket::new())?;
                    server.set_state_sync(ProtocolState::Game);
                }
            }
            ProtocolState::Game => {
                if let Some(packet) = read::<ClientboundKeepAlivePacket>(state, id, &data) {
                    send(&server, &ServerboundKeepAlivePacket::new(packet.id))?;
                } else if let Some(packet) = read::<ClientboundPingPacket>(state, id, &data) {
                    send(&server, &ServerboundPongPacket::new(packet.id))?;
                } else if read::<ClientboundChunkBatchFinishedPacket>(state, id, &data).is_some() {
                    send(&server, &ServerboundChunkBatchReceivedPacket::new(20.0))?;
                } else if let Some(packet) = read::<ClientboundPlayerPositionPacket>(state, id, &data) {
                    // The first teleport of a join is absolute
                    send(&server, &ServerboundAcceptTeleportationPacket {
                        teleport_id: packet.id,
                        x: packet.position.x,
                        y: packet.position.y,
                        z: packet.position.z,
                        yaw: packet.y_rot,
                        pitch: packet.x_rot,
                    })?;
                    send(&server, &ServerboundPlayerLoadedPacket::new())?;
                    send(&server, &ServerboundPunchPacket)?;
                } else if let Some(packet) = read::<ClientboundDisconnectPacket>(state, id, &data) {
                    goodbye = Some(packet.reason);
                }
            }
            _ => {}
        }
    }

    for (name, count) in &packets {
        println!("{count:6} {name}");
    }
    println!("encrypted: {}, compression: {}", codec.is_encryption_enabled(), codec.compression_threshold());
    if let Some(reason) = goodbye {
        println!("the server ended it: {reason}");
    }
    for (name, error) in &failures {
        println!("NOT DECODED {name}: {error}");
    }
    ensure!(server.state_sync() == ProtocolState::Game, "the login ended in {:?}", server.state_sync());
    // A server that could not read our answer stays silent
    ensure!(packets.keys().any(|name| name.starts_with("Game ")), "the server sent nothing after the login");
    ensure!(failures.is_empty(), "{} kinds of packets could not be decoded", failures.len());
    println!("the login works");
    Ok(())
}
