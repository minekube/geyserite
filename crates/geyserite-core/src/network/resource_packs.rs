//! How a client gets the resource packs of the server
//!
//! Ported from: org/geysermc/geyser/network/UpstreamPacketHandler.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/UpstreamPacketHandler.java

use std::collections::VecDeque;
use std::io::{Read, Seek, SeekFrom};
use std::sync::Arc;
use std::time::Duration;

use bedrock_protocol_rs::packet::{
    ResourcePackChunkDataPacket, ResourcePackChunkRequestPacket, ResourcePackClientResponsePacket,
    ResourcePackDataInfoPacket, ResourcePackResponse, ResourcePackStackPacket, ResourcePackType, ResourcePacksInfoPacket,
};
use geyserite_api::pack::ResourcePackOptionType;
use geyserite_api::AuthType;
use parking_lot::Mutex;
use tracing::{debug, info, warn};
use uuid::Uuid;

use super::handler::{LoginState, PacketHandler, PacketResult};
use crate::event::r#type::SessionLoadResourcePacksEventImpl;
use crate::geyser::Geyser;
use crate::pack::{ResourcePackHolder, CHUNK_SIZE};
use crate::privacy::runtime_detail;
use crate::registry::loader::ResourcePackLoader;
use crate::session::GeyserSession;
use crate::text::GeyserLocale;

/// The game shows its own text for this
const PACK_ERROR: &str = "disconnectionScreen.resourcePack";

/// Consoles can't keep up with the chunks of a big pack without a pause
const CHUNK_DELAY: Duration = Duration::from_millis(4 * 50);

/// How many chunks a client can always ask for at once, however small the packs are
const MIN_REQUESTED_CHUNKS: usize = 4096;
/// Far more than a version ever has. It is held until its chunk is sent.
const MAX_VERSION_LENGTH: usize = 256;

/// The packs a client downloads. A task of its own sends the chunks, so it is shared.
pub(super) struct PackTransfer {
    event: SessionLoadResourcePacksEventImpl,
    /// All chunks there are, so nobody needs to wait for more
    max_requests: usize,
    state: Mutex<TransferState>,
}

#[derive(Default)]
struct TransferState {
    packs: VecDeque<String>,
    chunks: VecDeque<ResourcePackChunkRequestPacket>,
    sending_chunks: bool,
    /// The client told that it is done
    finished: bool,
}

impl PackTransfer {
    /// Lets extensions choose the packs for the player, and tells the client about them
    pub(super) fn offer(session: &Arc<GeyserSession>) -> Arc<Self> {
        let config = &Geyser::current_config().gameplay;
        let mut event = SessionLoadResourcePacksEventImpl::new(session.clone());
        if let Some(geyser) = Geyser::try_instance() {
            geyser.event_bus().fire_event_else_kick(&mut event, session);
        }
        if !session.is_closed() {
            let integrated_pack = config.enable_integrated_pack && event.integrated_pack_registered();
            session.set_integrated_pack_active(integrated_pack);
            session.send_packet(&ResourcePacksInfoPacket {
                forced_to_accept: config.force_resource_packs || integrated_pack,
                has_addon_packs: false,
                scripting_enabled: false,
                forcing_server_packs_enabled: false,
                behavior_pack_infos: Vec::new(),
                resource_pack_infos: event.info_packet_entries(),
                world_template_id: Uuid::nil(),
                world_template_version: String::new(),
                vibrant_visuals_force_disabled: !session.allow_vibrant_visuals(),
            });
        }
        let chunks: u64 = event.packs().values().map(|pack| pack.codec().size().div_ceil(CHUNK_SIZE as u64)).sum();
        let max_requests = MIN_REQUESTED_CHUNKS.max(chunks as usize);
        Arc::new(Self { event, max_requests, state: Mutex::default() })
    }

    /// Queues a chunk. Returns whether nobody sends chunks yet, or nothing if the client asks for too much.
    fn request_chunk(&self, request: ResourcePackChunkRequestPacket) -> Option<bool> {
        let mut state = self.state.lock();
        let version_length = request.pack_version.as_ref().map_or(0, |version| version.len());
        if state.chunks.len() >= self.max_requests || version_length > MAX_VERSION_LENGTH {
            return None;
        }
        state.chunks.push_back(request);
        Some(!state.sending_chunks)
    }

    /// Queues packs, unless the client asks for more than were offered
    fn request_packs(&self, packs: Vec<String>) -> bool {
        let mut state = self.state.lock();
        state.packs.extend(packs);
        state.packs.len() <= self.event.packs().len()
    }

    /// Ported from: `UpstreamPacketHandler.sendPackDataInfo`
    fn send_pack_info(&self, session: &GeyserSession, requested: &str) {
        let mut parts = requested.split('_');
        let holder = parts.next().and_then(|id| Uuid::parse_str(id).ok()).and_then(|id| self.event.packs().get(&id));
        let (Some(holder), Some(version)) = (holder, parts.next()) else {
            debug!("{} requested a pack that wasn't offered", runtime_detail(&session.bedrock_username()));
            session.disconnect(PACK_ERROR);
            return;
        };
        let size = holder.codec().size();
        session.send_packet(&ResourcePackDataInfoPacket {
            pack_id: holder.uuid().to_string(),
            pack_version: Some(version.to_owned()),
            max_chunk_size: CHUNK_SIZE as u32,
            chunk_count: size.div_ceil(CHUNK_SIZE as u64) as u32,
            compressed_pack_size: size as i64,
            hash: holder.codec().sha256(),
            premium: false,
            pack_type: ResourcePackType::Resources,
        });
    }

    fn send_next_pack(&self, session: &GeyserSession) {
        let next = self.state.lock().packs.pop_front();
        if let Some(pack) = next {
            self.send_pack_info(session, &pack);
        }
    }

    /// Sends one chunk, and the next one after a pause
    ///
    /// Ported from: `UpstreamPacketHandler.processNextChunk`
    fn send_next_chunk(self: &Arc<Self>, session: &Arc<GeyserSession>) {
        let request = {
            let mut state = self.state.lock();
            let request = if session.is_closed() { None } else { state.chunks.pop_front() };
            state.sending_chunks = request.is_some();
            request
        };
        let Some(request) = request else { return };
        let last = match self.send_chunk(session, request) {
            Ok(last) => last,
            Err(reason) => {
                self.state.lock().chunks.clear();
                session.disconnect(reason);
                return;
            }
        };
        let transfer = self.clone();
        session.schedule_in_event_loop(CHUNK_DELAY, move |session| transfer.send_next_chunk(&session));
        if last {
            self.send_next_pack(session);
        }
    }

    /// Returns whether it was the last chunk of the pack
    fn send_chunk(&self, session: &GeyserSession, request: ResourcePackChunkRequestPacket) -> Result<bool, &'static str> {
        let Some(holder) = self.event.packs().get(&request.pack_id) else {
            debug!("{} requested a pack that wasn't offered", runtime_detail(&session.bedrock_username()));
            return Err(PACK_ERROR);
        };
        if let Some(url) = holder.codec().url() {
            // The client should have downloaded it, but couldn't
            ResourcePackLoader::test_remote_pack(session, url, holder);
            if !self.event.value(holder.uuid(), ResourcePackOptionType::Fallback, true) {
                return Err("Unable to provide downloaded resource pack. Contact an administrator!");
            }
        } else if self.state.lock().finished {
            return Err("Duplicate resource pack packet received!");
        }

        let index = u64::try_from(request.chunk_index).map_err(|_| PACK_ERROR)?;
        let (offset, chunk, last) = read_chunk(holder, index).map_err(|error| {
            warn!("Failed to read a resource pack: {error}");
            PACK_ERROR
        })?;
        session.send_packet_immediately(&ResourcePackChunkDataPacket {
            pack_id: request.pack_id,
            pack_version: request.pack_version,
            chunk_index: request.chunk_index,
            progress: offset as i64,
            data: chunk,
        });
        Ok(last)
    }
}

/// Returns where the chunk starts, its bytes and whether it is the last one
fn read_chunk(holder: &ResourcePackHolder, index: u64) -> std::io::Result<(u64, Vec<u8>, bool)> {
    let chunk_size = CHUNK_SIZE as u64;
    let offset = index.saturating_mul(chunk_size);
    let remaining = holder.codec().size().saturating_sub(offset);
    let mut chunk = vec![0; remaining.min(chunk_size) as usize];
    if !chunk.is_empty() {
        let mut pack = holder.codec().serialize()?;
        pack.seek(SeekFrom::Start(offset))?;
        pack.read_exact(&mut chunk)?;
    }
    Ok((offset, chunk, remaining <= chunk_size))
}

impl PacketHandler {
    pub(super) fn handle_resource_pack_response(&mut self, packet: ResourcePackClientResponsePacket) -> PacketResult {
        let session = self.session.clone();
        // Before the login there is nothing to respond to
        let Some(transfer) = self.packs.clone() else { return PacketResult::Failed };
        if session.is_closed() {
            return PacketResult::Handled;
        }
        if transfer.state.lock().finished {
            session.disconnect("Illegal duplicate resource pack response packet received!");
            return PacketResult::Handled;
        }

        match packet.response {
            ResourcePackResponse::Completed => {
                transfer.state.lock().finished = true;
                self.state = LoginState::Playing;
                join(&session);
                info!(
                    "{}",
                    GeyserLocale::get_locale_string_log_args(
                        "geyser.network.connect",
                        &[&format!("{} ({})", runtime_detail(&session.bedrock_username()), session.protocol_version())]
                    )
                );
            }
            ResourcePackResponse::SendPacks => {
                // Clients can send this without any pack, and expect no answer then
                if !packet.pack_ids.is_empty() {
                    if transfer.request_packs(packet.pack_ids) {
                        transfer.send_next_pack(&session);
                    } else {
                        session.disconnect(PACK_ERROR);
                    }
                }
            }
            ResourcePackResponse::HaveAllPacks => { session.send_packet(&ResourcePackStackPacket {
                // Lets the player choose whether to download them
                forced_to_accept: false,
                resource_packs: transfer.event.ordered_packs(),
                game_version: "*".to_string(),
                experiments: Vec::new(),
                experiments_previously_toggled: false,
                has_editor_packs: false,
                editor_pack_types: Vec::new(),
            }); }
            ResourcePackResponse::Refused | ResourcePackResponse::None => session.disconnect(PACK_ERROR),
        }
        PacketResult::Handled
    }

    pub(super) fn handle_resource_pack_chunk_request(&mut self, packet: ResourcePackChunkRequestPacket) -> PacketResult {
        let Some(transfer) = &self.packs else { return PacketResult::Failed };
        if self.session.is_closed() {
            return PacketResult::Handled;
        }
        match transfer.request_chunk(packet) {
            Some(true) => transfer.send_next_chunk(&self.session),
            Some(false) => {}
            None => self.session.disconnect(PACK_ERROR),
        }
        PacketResult::Handled
    }
}

/// Joins the Java server, or shows the player how to log in to it
fn join(session: &GeyserSession) {
    if session.remote_server().auth_type != AuthType::Online {
        session.authenticate(&session.bedrock_username());
    } else if !log_in_known_player(session) {
        // The window to log in needs a world to be shown in
        session.connect();
    }
}

/// Uses the Java account the player logged in to before. Returns whether there is one.
///
/// Ported from: `UpstreamPacketHandler.couldLoginUserByName`
fn log_in_known_player(session: &GeyserSession) -> bool {
    let Some(geyser) = Geyser::try_instance() else { return false };
    let name = session.bedrock_username();
    if let Some(chain) = geyser.auth_chain_for(&name) {
        info!(
            "{}",
            GeyserLocale::get_locale_string_log_args("geyser.auth.stored_credentials", &[&runtime_detail(&name).to_string()])
        );
        session.authenticate_with_auth_chain(chain);
        return true;
    }
    let pending = session.xuid().and_then(|xuid| geyser.pending_microsoft_authentication().get_task(&xuid));
    pending.is_some_and(|login| login.result().is_some() && session.on_microsoft_login_complete(&login))
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn handler() -> (PacketHandler, Arc<PackTransfer>) {
        let session = GeyserSession::shared_for_test().await;
        let mut handler = PacketHandler::new(session.clone());
        let transfer = PackTransfer::offer(&session);
        // As if a chunk was just sent, so that the others wait
        transfer.state.lock().sending_chunks = true;
        handler.packs = Some(transfer.clone());
        (handler, transfer)
    }

    #[tokio::test]
    async fn a_client_can_only_ask_for_so_many_chunks() {
        let (mut handler, transfer) = handler().await;
        for _ in 0..transfer.max_requests {
            handler.handle_resource_pack_chunk_request(Default::default());
        }
        assert!(!handler.session.is_closed());
        handler.handle_resource_pack_chunk_request(Default::default());
        assert!(handler.session.is_closed());

        let (mut handler, _) = self::handler().await;
        let pack_version = Some("1".repeat(MAX_VERSION_LENGTH + 1));
        handler.handle_resource_pack_chunk_request(ResourcePackChunkRequestPacket { pack_version, ..Default::default() });
        assert!(handler.session.is_closed());
    }

    #[tokio::test]
    async fn a_client_can_only_ask_for_packs_that_exist() {
        let (mut handler, transfer) = handler().await;
        let pack_ids = vec!["a".to_owned(); transfer.event.packs().len() + 1];
        let response = ResourcePackResponse::SendPacks;
        handler.handle_resource_pack_response(ResourcePackClientResponsePacket { response, pack_ids });
        assert!(handler.session.is_closed());
    }
}
